use super::validate_fields;

#[test]
fn malformed_extension_fields_identify_the_first_invalid_pair() {
    let keys = ["A".into(), "B".into()];
    let values = ["user".into(), "token".into()];
    assert_eq!(validate_fields(&keys, &values), Ok(()));
    assert_eq!(validate_fields(&keys, &values[..1]), Err(1));
    assert_eq!(validate_fields(&keys[..1], &values), Err(1));
    assert_eq!(validate_fields(&keys, &[" ".into()]), Err(0));
    assert_eq!(validate_fields(&["A".into(), " ".into()], &values), Err(1));
    assert_eq!(validate_fields(&["A".into(), "A".into()], &values), Err(1));
}
