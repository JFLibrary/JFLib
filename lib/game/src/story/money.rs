// money -- a wallet in whole numbers of the smallest unit (Pfennig in 1912: 1 Mark = 100 Pfennig), never a float
//
//   Wallet { balance, credit }   earn adds; pay takes and is refused where the balance would fall below -credit
//                                (credit 0: never below zero); charge takes even beyond (a debt); balances saturate
//                                at +-MONEY_MAX
//   format_money(v, sep)         "3,50", "-0,05", "1234,00": major units, the separator, two digits

use alloc::format;
use alloc::string::String;

/// where balances saturate: 10^15 of the smallest unit
pub const MONEY_MAX: i64 = 1_000_000_000_000_000;

/// smallest units in a major unit (Pfennig in a Mark)
pub const MINOR_PER_MAJOR: i64 = 100;

/// why a payment was refused
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotEnoughMoney {
    /// the balance
    pub have: i64,
    /// the payment
    pub need: i64,
}

/// money: a balance and how far it may go below zero through pay
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wallet {
    /// the balance in the smallest unit (negative: a debt)
    pub balance: i64,
    /// how far pay may take the balance below zero (0: not at all)
    pub credit: i64,
}

impl Wallet {
    /// a wallet with a balance and no credit
    pub const fn new(balance: i64) -> Wallet {
        Wallet { balance, credit: 0 }
    }

    /// money in (a negative amount is taken as 0)
    pub fn earn(&mut self, amount: i64) {
        self.balance = self.balance.saturating_add(amount.max(0)).min(MONEY_MAX);
    }

    /// could pay `amount` now
    pub fn can_pay(&self, amount: i64) -> bool {
        self.balance.saturating_sub(amount.max(0)) >= -self.credit.max(0)
    }

    /// money out; refused (nothing changes) where the balance would fall below -credit
    pub fn pay(&mut self, amount: i64) -> Result<(), NotEnoughMoney> {
        if !self.can_pay(amount) {
            return Err(NotEnoughMoney { have: self.balance, need: amount });
        }
        self.charge(amount);
        Ok(())
    }

    /// money out, also into debt
    pub fn charge(&mut self, amount: i64) {
        self.balance = self.balance.saturating_sub(amount.max(0)).max(-MONEY_MAX);
    }
}

/// an amount as major units, `sep` and two digits of the minor unit: 350 -> "3,50", -5 -> "-0,05"
pub fn format_money(v: i64, sep: char) -> String {
    let neg = v < 0;
    let a = v.unsigned_abs();
    let m = MINOR_PER_MAJOR as u64;
    format!("{}{}{}{:02}", if neg { "-" } else { "" }, a / m, sep, a % m)
}
