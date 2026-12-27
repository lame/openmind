//! What the lines of a money report are called. The same words as on the page with the books.

use openmind_core::books::Account;

use super::Language;

pub(crate) struct ReportWords {
    pub(crate) title: &'static str,
    pub(crate) month: &'static str,
    pub(crate) income: &'static str,
    pub(crate) costs: &'static str,
    pub(crate) result: &'static str,
    pub(crate) has: &'static str,
    pub(crate) owes: &'static str,
    /// Whether the month can still change.
    pub(crate) closed: &'static str,
    pub(crate) open: &'static str,
}

const ENGLISH: ReportWords = ReportWords {
    title: "Money report",
    month: "Month",
    income: "Income",
    costs: "Costs",
    result: "Income less costs",
    has: "What the studio has at the end of the month",
    owes: "What it owes at the end of the month",
    closed: "This month is closed.",
    open: "This month is not closed yet, so it can still change.",
};

const SPANISH: ReportWords = ReportWords {
    title: "Informe de dinero",
    month: "Mes",
    income: "Ingresos",
    costs: "Gastos",
    result: "Ingresos menos gastos",
    has: "Lo que tiene el estudio al final del mes",
    owes: "Lo que debe al final del mes",
    closed: "Este mes está cerrado.",
    open: "Este mes todavía no está cerrado, así que puede cambiar.",
};

pub(crate) fn report(language: Language) -> &'static ReportWords {
    match language {
        Language::English => &ENGLISH,
        Language::Spanish => &SPANISH,
    }
}

pub(crate) fn account(account: &Account, language: Language) -> &'static str {
    let (english, spanish) = match account {
        Account::CashOnHand => ("Cash in the drawer", "Efectivo en la caja"),
        Account::ProviderClearing => ("At Stripe", "En Stripe"),
        Account::Bank => (
            "At the bank, as far as it came from here",
            "En el banco, hasta donde llegó desde aquí",
        ),
        Account::Receivable => ("Sold and not paid yet", "Vendido y todavía sin pagar"),
        Account::DeferredRevenue => ("Paid and not used yet", "Pagado y todavía sin usar"),
        Account::GiftCardLiability => ("Left on gift cards", "Lo que queda en tarjetas de regalo"),
        Account::ClientCredit => ("Credit of clients", "Crédito de clientes"),
        Account::TaxPayable => ("Tax", "Impuestos"),
        Account::TipsPayable => ("Tips", "Propinas"),
        Account::InstructorPayable => ("For instructors", "Para instructores"),
        Account::RevenueClasses => ("Classes and sessions", "Clases y sesiones"),
        Account::RevenueCourses => ("Courses and workshops", "Cursos y talleres"),
        Account::RevenueMemberships => ("Memberships", "Membresías"),
        Account::RevenueRetail => ("Things to take home", "Cosas para llevar"),
        Account::RevenueRental => ("Rent of rooms", "Alquiler de salas"),
        Account::RevenueVideo => ("Videos", "Videos"),
        Account::RevenueFees => ("Fees", "Cargos"),
        Account::BreakageIncome => ("Paid for and never used", "Pagado y nunca usado"),
        Account::ProcessingFees => ("Fees of Stripe", "Comisiones de Stripe"),
        Account::PlatformFees => ("Share of Openmind Cloud", "Parte de Openmind Cloud"),
        Account::InstructorCost => ("Instructors", "Instructores"),
        Account::OtherExpense => ("Other costs", "Otros gastos"),
        Account::DisputeLoss => (
            "Payments that banks took back",
            "Pagos que los bancos retiraron",
        ),
        Account::OpeningEquity => ("What it started with", "Con lo que empezó"),
        Account::DueBetweenStudios(_) => ("Between studios", "Entre estudios"),
    };
    match language {
        Language::English => english,
        Language::Spanish => spanish,
    }
}
