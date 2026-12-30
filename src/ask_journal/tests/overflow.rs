use super::*;

#[test]
fn journal_overflow_preserves_live_requests_through_reconciliation() {
    let mut journal = vec![ask("writing"), ask("oldest")];
    crate::ask_journal::writing(&mut journal, &key("writing"));
    for index in 0..MAX_ENTRIES {
        note(&mut journal, ask(&format!("next-{index}")), NOW + 1);
    }
    assert_eq!(journal.len(), MAX_ENTRIES + 2);

    let mut failure = journal.clone();
    crate::ask_journal::interrupt(&mut failure, &key("writing"), NOW + 2);
    assert_eq!(loss_count(&failure, "20260827_3"), 1);

    let bytes = serde_json::to_vec(&journal).unwrap();
    let mut recovered = serde_json::from_slice(&bytes).unwrap();
    assert!(reconcile_at_startup(&mut recovered, NOW + 3));
    assert_eq!(loss_count(&recovered, "20260827_3"), MAX_ENTRIES + 2);
    assert!(matches!(
        recovered[0].state,
        AskState::Lost {
            cause: LostCause::DeliveryUnknown,
            ..
        }
    ));
}
