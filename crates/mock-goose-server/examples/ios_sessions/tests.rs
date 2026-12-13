use super::verify_events;

fn events(symbols: &str) -> String {
    symbols
        .chars()
        .map(|symbol| {
            let (method, session_id) = match symbol {
                's' => ("session/load", Some("seed")),
                'c' => ("session/load", Some("certificate")),
                'p' => ("session/prompt", Some("seed")),
                'd' => ("session/delete", Some("certificate")),
                'x' => ("session/delete", Some("seed")),
                _ => ("session/list", None),
            };
            format!(
                "{}\n",
                serde_json::json!({"method": method, "sessionId": session_id})
            )
        })
        .collect()
}

#[test]
fn cancel_requires_an_independent_refresh_before_the_only_delete() {
    let check = |symbols| verify_events(&events(symbols), "seed", "certificate");
    assert!(check("....sp.c.....d..s").is_ok());
    for bad in [
        "....sp.c...d..s",
        "....sp.c...d..d..s",
        "....sp.c.....x..s",
        "....sp.c.....d..",
        "....spp.c.....d..s",
        "....sp.s.....d..s",
        "....sp.c.....d.s",
    ] {
        assert!(check(bad).is_err(), "accepted {bad}");
    }
}
