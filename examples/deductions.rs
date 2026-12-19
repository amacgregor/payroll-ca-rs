//! How to work out the deductions for one pay. Run it with `cargo run --example deductions`.

use payroll_ca::{Edition, Error, Place, Province, Request, Varies};

fn main() {
    let edition = Edition::for_date(2027, 3, 12).expect("no edition for that date");

    // 1. A biweekly salary of $2,500 in Ontario, with the basic claim amounts.
    let pay = Request::salary(Place::Other(Province::ON), 26, 250_000).calculate(edition).unwrap();
    println!(
        "1. tax {:?} (federal {:?}, provincial {:?}) cpp {} ei {} net {:?}",
        pay.tax, pay.federal_tax, pay.provincial_tax, pay.cpp, pay.ei, pay.net_pay
    );

    // 2. TD1 claim amounts, pension contributions, union dues, and the year so far.
    let pay = Request::salary(Place::Other(Province::BC), 26, 400_000)
        .federal_claim(2_000_000)
        .provincial_claim(1_500_000)
        .pension_contributions(10_000)
        .union_dues(2_500)
        .pensionable_ytd(6_000_000)
        .cpp_ytd(350_000)
        .ei_ytd(95_000)
        .calculate(edition)
        .unwrap();
    println!("2. tax {:?} cpp {} cpp2 {} ei {} employer ei {} net {:?}", pay.tax, pay.cpp, pay.cpp2, pay.ei, pay.employer_ei, pay.net_pay);

    // 3. A $5,000 bonus with the regular pay.
    let pay = Request::salary(Place::Other(Province::AB), 26, 250_000).bonus(500_000).calculate(edition).unwrap();
    println!("3. tax {:?} tax on the bonus {:?} cpp {} ei {} net {:?}", pay.tax, pay.lump_tax, pay.cpp, pay.ei, pay.net_pay);

    // 4. Quebec: `cpp` is QPP, and `provincial_tax` is Quebec income tax.
    let pay = Request::salary(Place::Quebec, 52, 120_000).calculate(edition).unwrap();
    println!(
        "4. federal {:?} quebec {:?} qpp {} ei {} qpip {} net {:?}",
        pay.federal_tax, pay.provincial_tax, pay.cpp, pay.ei, pay.qpip, pay.net_pay
    );

    // 5. A commission of $8,000 with Form TD1X: $90,000 for the year, with $12,000 of expenses.
    let pay = Request::commission(Place::Other(Province::MB), 800_000, 9_000_000, 1_200_000).days_since_last(30).calculate(edition).unwrap();
    println!("5. tax {:?} cpp {} ei {} net {:?}", pay.tax, pay.cpp, pay.ei, pay.net_pay);

    // 6. Hourly pay that varies: the tenth weekly pay, after $9,000 so far.
    let so_far = Varies { pay_ytd: 900_000, tax_ytd: 157_000, ..Varies::default() };
    let pay = Request::salary(Place::Other(Province::NS), 52, 130_000)
        .varies(10, so_far)
        .pensionable_ytd(900_000)
        .cpp_ytd(49_500)
        .ei_ytd(14_760)
        .calculate(edition)
        .unwrap();
    println!("6. tax {:?} cpp {} ei {} net {:?}", pay.tax, pay.cpp, pay.ei, pay.net_pay);

    // 7. An employer's share: workers' compensation at 1.25%.
    let pay = Request::salary(Place::Other(Province::SK), 24, 300_000).workers_comp_rate(1_250).calculate(edition).unwrap();
    println!("7. employer cpp {} employer ei {} workers' compensation {:?}", pay.employer_cpp, pay.employer_ei, pay.workers_comp.map(|w| w.premium));

    // 8. A request that the rules have no meaning for is refused. Match on the variant.
    match Request::salary(Place::Other(Province::ON), 26, 250_000).pensionable_months(13).calculate(edition) {
        Err(Error::PensionableMonths) => println!("8. refused: {}", Error::PensionableMonths),
        other => println!("8. {other:?}"),
    }

    // The builder makes a plain struct with public fields, so this works too.
    let request = Request { union_dues: 2_500, ..Request::new(Place::Other(Province::ON), 26, 250_000) };
    assert_eq!(request, Request::salary(Place::Other(Province::ON), 26, 250_000).union_dues(2_500).build());
}
