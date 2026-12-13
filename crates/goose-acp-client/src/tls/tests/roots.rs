use super::*;

#[test]
fn webpki_accepts_a_locally_trusted_server_with_the_right_name() {
    ensure_crypto_provider();
    let mut roots = default_roots();
    assert_eq!(roots.roots, webpki_roots::TLS_SERVER_ROOTS);
    // Only this in-memory handshake trusts the fixture for goose.test.
    roots.add(cert()).unwrap();
    let connector = Connector::Rustls(Arc::new(webpki_config(roots)));
    assert_eq!(
        handshake(&connector, &rustls::version::TLS13).unwrap(),
        rustls::ProtocolVersion::TLSv1_3,
    );
}
