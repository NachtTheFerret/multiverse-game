//! The accounts add up over a long run of sales, creations and destructions.

use sim::ledger::{Amount, CurrencyId, GoodId, Ledger, Movement, Quantity, Sink, Source};

#[test]
fn totals_stay_exact_over_many_applied_and_refused_operations() {
    let currency = CurrencyId::new(0);
    let good = GoodId::new(0);
    let mut ledger = Ledger::new(&[(currency, Amount::new(100)); 5]).unwrap();
    let accounts: Vec<_> = ledger.accounts().collect();
    let mut refused = 0;

    for step in 0..1_000 {
        let seller = accounts[step % 5];
        let buyer = accounts[(step + 2) % 5];
        let created = Movement::Create {
            to: seller,
            good,
            quantity: Quantity::new(3),
            source: Source::Test,
        };
        let sale = [
            Movement::Deliver {
                from: seller,
                to: buyer,
                good,
                quantity: Quantity::new(2),
            },
            Movement::Pay {
                from: buyer,
                to: seller,
                currency,
                amount: Amount::new(step as u64 % 250),
            },
        ];
        let used = Movement::Destroy {
            from: buyer,
            good,
            quantity: Quantity::new(1),
            sink: Sink::Test,
        };
        for operation in [&[created][..], &sale, &[used]] {
            refused += u32::from(ledger.apply(operation).is_err());
            assert_eq!(ledger.check_totals(), Ok(()), "step {step}");
        }
    }

    assert!(refused > 0 && refused < 3_000);
}
