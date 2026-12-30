mod roots;

use super::*;

use rustls_pki_types::PrivatePkcs8KeyDer;

const CERT: &[u8] = include_bytes!("../../tests/fixtures/pinned-cert.der");
const KEY: &[u8] = include_bytes!("../../tests/fixtures/pinned-key.der");

fn cert() -> CertificateDer<'static> {
    CertificateDer::from(CERT.to_vec())
}

fn pin() -> [u8; 32] {
    Sha256::digest(CERT).into()
}

fn server_config(version: &'static rustls::SupportedProtocolVersion) -> rustls::ServerConfig {
    ensure_crypto_provider();
    rustls::ServerConfig::builder_with_protocol_versions(&[version])
        .with_no_client_auth()
        .with_single_cert(vec![cert()], PrivatePkcs8KeyDer::from(KEY.to_vec()).into())
        .unwrap()
}

fn pipe(from: &mut rustls::Connection, to: &mut rustls::Connection) -> Result<(), rustls::Error> {
    let mut wire = Vec::new();
    while from.wants_write() {
        from.write_tls(&mut wire).unwrap();
    }
    let mut cursor = std::io::Cursor::new(&wire[..]);
    while cursor.position() < wire.len() as u64 {
        to.read_tls(&mut cursor).unwrap();
        to.process_new_packets()?;
    }
    Ok(())
}

fn handshake(
    connector: &Connector,
    version: &'static rustls::SupportedProtocolVersion,
) -> Result<rustls::ProtocolVersion, rustls::Error> {
    let Connector::Rustls(config) = connector else {
        panic!("build_connector must hand back a rustls connector")
    };
    let client = rustls::ClientConnection::new(
        Arc::clone(config),
        ServerName::try_from("goose.test").unwrap(),
    )
    .unwrap();
    let server = rustls::ServerConnection::new(Arc::new(server_config(version))).unwrap();
    let mut client = rustls::Connection::Client(client);
    let mut server = rustls::Connection::Server(server);

    for _ in 0..10 {
        pipe(&mut client, &mut server)?;
        pipe(&mut server, &mut client)?;
        if !client.is_handshaking() && !server.is_handshaking() {
            return Ok(client.protocol_version().unwrap());
        }
    }
    panic!("handshake never settled")
}

#[test]
fn parses_colon_hex_fingerprint() {
    let s = "AB:CD:".repeat(16);
    let s = s.trim_end_matches(':');
    let fp = parse_fingerprint(s).unwrap().unwrap();
    assert_eq!(fp[0], 0xAB);
    assert_eq!(fp[1], 0xCD);
    assert_eq!(format_fingerprint(&fp), s);
}

#[test]
fn parses_bare_hex_and_rejects_garbage() {
    let bare = "ab".repeat(32);
    assert!(parse_fingerprint(&bare).unwrap().is_some());
    assert!(parse_fingerprint("").unwrap().is_none());
    assert!(parse_fingerprint("   ").unwrap().is_none());
    assert!(parse_fingerprint("zz".repeat(32).as_str()).is_err());
    assert!(parse_fingerprint("abcd").is_err());
}

#[test]
fn the_verifier_pins_the_exact_der_and_names_what_it_saw() {
    ensure_crypto_provider();
    let verifier = FingerprintVerifier {
        fingerprint: pin(),
        provider: CryptoProvider::get_default().cloned().unwrap(),
    };
    let name = ServerName::try_from("goose.test").unwrap();
    let now = UnixTime::now();

    assert!(
        verifier
            .verify_server_cert(&cert(), &[], &name, &[], now)
            .is_ok(),
        "the pinned certificate itself must be accepted, or no self-signed goose is reachable"
    );

    let impostor = CertificateDer::from(vec![0x30, 0x82, 0x01, 0x02]);
    let err = verifier
        .verify_server_cert(&impostor, &[], &name, &[], now)
        .unwrap_err();
    let seen: [u8; 32] = Sha256::digest([0x30, 0x82, 0x01, 0x02]).into();
    assert_eq!(
        err,
        rustls::Error::General(format!(
            "server certificate fingerprint mismatch (got {})",
            format_fingerprint(&seen)
        )),
        "a different certificate must be refused, and the message must quote its fingerprint"
    );
}

#[derive(Debug)]
struct Signed {
    message: Vec<u8>,
    cert: CertificateDer<'static>,
    dss: DigitallySignedStruct,
}

#[derive(Debug)]
struct Spy {
    inner: FingerprintVerifier,
    seen: std::sync::Mutex<Vec<Signed>>,
}

impl Spy {
    fn record(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) {
        self.seen.lock().unwrap().push(Signed {
            message: message.to_vec(),
            cert: cert.clone().into_owned(),
            dss: dss.clone(),
        });
    }
}

impl ServerCertVerifier for Spy {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        self.inner
            .verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.record(message, cert, dss);
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.record(message, cert, dss);
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn verifier() -> FingerprintVerifier {
    ensure_crypto_provider();
    FingerprintVerifier {
        fingerprint: pin(),
        provider: CryptoProvider::get_default().cloned().unwrap(),
    }
}

fn signature_from_a_real_handshake(version: &'static rustls::SupportedProtocolVersion) -> Signed {
    let spy = Arc::new(Spy {
        inner: verifier(),
        seen: std::sync::Mutex::new(Vec::new()),
    });
    let as_verifier: Arc<dyn ServerCertVerifier> = spy.clone();
    let config = rustls::ClientConfig::builder()
        .dangerous()
        .with_custom_certificate_verifier(as_verifier)
        .with_no_client_auth();
    handshake(&Connector::Rustls(Arc::new(config)), version).unwrap();

    let mut seen = spy.seen.lock().unwrap();
    assert_eq!(
        seen.len(),
        1,
        "one handshake signature per handshake, or the hook under test never ran"
    );
    seen.pop().unwrap()
}

#[test]
fn a_pin_does_not_excuse_a_bad_handshake_signature() {
    assert!(
        verifier()
            .supported_verify_schemes()
            .contains(&SignatureScheme::ECDSA_NISTP256_SHA256),
        "the certificate under test is P-256; without that scheme offered no server can answer"
    );

    for version in [&rustls::version::TLS13, &rustls::version::TLS12] {
        let tls13 = version.version == rustls::ProtocolVersion::TLSv1_3;
        let signed = signature_from_a_real_handshake(version);
        let check = |message: &[u8]| {
            if tls13 {
                verifier().verify_tls13_signature(message, &signed.cert, &signed.dss)
            } else {
                verifier().verify_tls12_signature(message, &signed.cert, &signed.dss)
            }
        };
        assert!(
            check(&signed.message).is_ok(),
            "the server's own signature must verify ({version:?})"
        );

        let mut tampered = signed.message.clone();
        tampered[0] ^= 0x01;
        assert!(
            check(&tampered).is_err(),
            "one flipped bit of transcript must invalidate the signature ({version:?})"
        );
    }
}

#[test]
fn a_pinned_connector_completes_a_real_handshake_and_a_wrong_pin_does_not() {
    let pinned = build_connector(Some(pin()));
    assert_eq!(
        handshake(&pinned, &rustls::version::TLS13).unwrap(),
        rustls::ProtocolVersion::TLSv1_3,
        "a pinned client must reach a goose serve --tls certificate over TLS 1.3"
    );
    assert_eq!(
        handshake(&pinned, &rustls::version::TLS12).unwrap(),
        rustls::ProtocolVersion::TLSv1_2,
        "a pinned client must reach one over TLS 1.2 too"
    );

    let mut wrong = pin();
    wrong[0] ^= 0xFF;
    let err = handshake(&build_connector(Some(wrong)), &rustls::version::TLS13).unwrap_err();
    assert!(
        err.to_string().contains("fingerprint mismatch"),
        "a mistyped pin must fail as a mismatch, not as some unrelated TLS error: {err}"
    );
}

#[test]
fn an_unpinned_connector_still_demands_a_real_chain() {
    let err = handshake(&build_connector(None), &rustls::version::TLS13).unwrap_err();
    assert_eq!(
        err,
        rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer),
        "an unpinned client must reject a self-signed certificate as unrooted"
    );
}
