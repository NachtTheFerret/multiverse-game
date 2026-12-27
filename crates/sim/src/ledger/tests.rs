use super::*;

const CREDIT: CurrencyId = CurrencyId::new(0);
const ORE: GoodId = GoodId::new(0);

// Two accounts with 100 and 50 units of money, and 10 units of ore for the second.
fn market() -> (Ledger, AccountId, AccountId) {
    let mut ledger = Ledger::new(&[(CREDIT, Amount::new(100)), (CREDIT, Amount::new(50))]).unwrap();
    let mut accounts = ledger.accounts();
    let (buyer, seller) = (accounts.next().unwrap(), accounts.next().unwrap());
    ledger.apply(&[create(seller, 10)]).unwrap();
    (ledger, buyer, seller)
}

fn pay(from: AccountId, to: AccountId, units: u64) -> Movement {
    Movement::Pay {
        from,
        to,
        currency: CREDIT,
        amount: Amount::new(units),
    }
}

fn deliver(from: AccountId, to: AccountId, units: u64) -> Movement {
    Movement::Deliver {
        from,
        to,
        good: ORE,
        quantity: Quantity::new(units),
    }
}

fn create(to: AccountId, units: u64) -> Movement {
    Movement::Create {
        to,
        good: ORE,
        quantity: Quantity::new(units),
        source: Source::Test,
    }
}

fn destroy(from: AccountId, units: u64) -> Movement {
    Movement::Destroy {
        from,
        good: ORE,
        quantity: Quantity::new(units),
        sink: Sink::Test,
    }
}

// The operation must be refused for that reason and leave the ledger as it was.
fn assert_refused(ledger: &mut Ledger, movements: &[Movement], reason: LedgerError) {
    let before = ledger.clone();
    assert_eq!(ledger.apply(movements), Err(reason));
    assert_eq!(*ledger, before);
}

#[test]
fn moves_money_and_goods_in_one_sale() {
    let (mut ledger, buyer, seller) = market();

    ledger
        .apply(&[pay(buyer, seller, 30), deliver(seller, buyer, 4)])
        .unwrap();

    assert_eq!(ledger.money(buyer, CREDIT), Amount::new(70));
    assert_eq!(ledger.money(seller, CREDIT), Amount::new(80));
    assert_eq!(ledger.goods(buyer, ORE), Quantity::new(4));
    assert_eq!(ledger.goods(seller, ORE), Quantity::new(6));
    assert_eq!(ledger.check_totals(), Ok(()));
}

#[test]
fn refuses_a_whole_sale_when_the_goods_are_missing() {
    let (mut ledger, buyer, seller) = market();

    assert_refused(
        &mut ledger,
        &[pay(buyer, seller, 30), deliver(seller, buyer, 11)],
        LedgerError::NotEnoughGoods(seller),
    );
}

#[test]
fn pays_everything_it_holds_but_not_one_unit_more() {
    let (mut ledger, buyer, seller) = market();

    assert_refused(
        &mut ledger,
        &[pay(buyer, seller, 101)],
        LedgerError::NotEnoughMoney(buyer),
    );
    ledger.apply(&[pay(buyer, seller, 100)]).unwrap();

    assert_eq!(ledger.money(buyer, CREDIT), Amount::new(0));
}

#[test]
fn lets_a_movement_use_what_an_earlier_one_brought() {
    let (mut ledger, buyer, seller) = market();

    ledger
        .apply(&[pay(buyer, seller, 100), pay(seller, buyer, 150)])
        .unwrap();

    assert_eq!(ledger.money(buyer, CREDIT), Amount::new(150));
}

#[test]
fn cannot_spend_the_same_money_twice_in_one_operation() {
    let (mut ledger, buyer, seller) = market();

    assert_refused(
        &mut ledger,
        &[pay(buyer, seller, 60), pay(buyer, seller, 60)],
        LedgerError::NotEnoughMoney(buyer),
    );
}

#[test]
fn keeps_an_account_unchanged_when_it_pays_itself() {
    let (mut ledger, buyer, _) = market();
    let before = ledger.clone();

    ledger.apply(&[pay(buyer, buyer, 100)]).unwrap();

    assert_eq!(ledger, before);
}

#[test]
fn counts_what_is_created_and_destroyed() {
    let (mut ledger, _, seller) = market();

    ledger.apply(&[destroy(seller, 7)]).unwrap();

    assert_eq!(ledger.goods(seller, ORE), Quantity::new(3));
    assert_eq!(ledger.check_totals(), Ok(()));
}

#[test]
fn refuses_to_destroy_goods_it_does_not_hold() {
    let (mut ledger, buyer, _) = market();

    assert_refused(
        &mut ledger,
        &[destroy(buyer, 1)],
        LedgerError::NotEnoughGoods(buyer),
    );
}

#[test]
fn refuses_an_account_that_was_never_opened() {
    let (mut ledger, buyer, _) = market();
    let mut other = Ledger::default();
    let stranger = (0..3).map(|_| other.open_account()).last().unwrap();

    assert_refused(
        &mut ledger,
        &[pay(buyer, stranger, 1)],
        LedgerError::UnknownAccount(stranger),
    );
    assert_refused(
        &mut ledger,
        &[create(stranger, 1)],
        LedgerError::UnknownAccount(stranger),
    );
}

#[test]
fn refuses_a_total_too_large_to_be_counted() {
    let (mut ledger, buyer, _) = market();

    assert_refused(
        &mut ledger,
        &[create(buyer, u64::MAX)],
        LedgerError::TooLarge,
    );
    let shares = [(CREDIT, Amount::new(u64::MAX)), (CREDIT, Amount::new(1))];
    assert_eq!(Ledger::new(&shares), Err(LedgerError::TooLarge));
}

#[test]
fn leaves_no_trace_of_a_movement_of_nothing() {
    let (mut ledger, buyer, seller) = market();
    let before = ledger.clone();

    ledger
        .apply(&[
            pay(buyer, seller, 0),
            deliver(buyer, seller, 0),
            create(buyer, 0),
            destroy(buyer, 0),
        ])
        .unwrap();

    assert_eq!(ledger, before);
}

#[test]
fn never_gives_the_same_number_to_two_accounts() {
    let (mut ledger, buyer, seller) = market();

    let third = ledger.open_account();

    assert!(third != buyer && third != seller);
    assert_eq!(ledger.accounts().count(), 3);
}

#[test]
fn reports_money_that_appeared_from_nowhere() {
    let (mut ledger, buyer, _) = market();

    ledger.set(buyer, Asset::Money(CREDIT), 101);

    assert_eq!(ledger.check_totals(), Err(Imbalance::Money(CREDIT)));
}

#[test]
fn reports_goods_that_vanished() {
    let (mut ledger, _, seller) = market();

    ledger.set(seller, Asset::Good(ORE), 9);

    assert_eq!(ledger.check_totals(), Err(Imbalance::Goods(ORE)));
}
