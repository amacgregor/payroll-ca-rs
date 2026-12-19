//! `oracle pier`: one T4 slip for the CRA's yearly review. The names are those of `schema/pier-request.schema.json`
//! and `schema/pier-result.schema.json`.

use super::{keys, object, opt, put, year, Refused};
use payroll_ca::review::{Review, Slip};
use payroll_ca::{Place, Province};
use serde_json::{Map, Value};

/// The fields for CPP, which a slip for Quebec does not have.
const CPP: [&str; 6] = ["PM", "P", "n", "box16", "box16A", "box26"];
const NUMBERS: [&str; 10] = ["year", "box18", "box24", "ER", "PM", "P", "n", "box16", "box16A", "box26"];

pub fn place(name: &str) -> Option<Place> {
    if name == "QC" {
        Some(Place::Quebec)
    } else {
        Province::from_code(name).map(Place::Other)
    }
}

/// The slip of a request.
pub fn slip(j: &Value) -> Result<Slip, String> {
    let o = object(j, "a request")?;
    keys(o, &NUMBERS, &["province"])?;
    let year = year(o)?;
    let name = o.get("province").ok_or("missing field province")?.as_str().ok_or("province must be a string")?;
    let place = place(name).ok_or(format!("unknown province {name}"))?;
    let mut s = Slip::new(year, place);
    let set = |field: &mut i64, k: &str| -> Result<(), String> {
        if let Some(v) = opt(o, k) {
            // The oracle refuses a field for CPP in Quebec, even with its default. The typed API cannot tell
            // a default that is given from one that is not.
            if place == Place::Quebec && CPP.contains(&k) && v == *field {
                return Err(format!("{k} is given for Quebec with its default"));
            }
            *field = v;
        }
        Ok(())
    };
    set(&mut s.pensionable_months, "PM")?;
    set(&mut s.cpp, "box16")?;
    set(&mut s.cpp2, "box16A")?;
    set(&mut s.ei, "box18")?;
    set(&mut s.insurable_earnings, "box24")?;
    set(&mut s.pensionable_earnings, "box26")?;
    set(&mut s.ei_multiple, "ER")?;
    s.pay_periods = opt(o, "P");
    s.pensionable_pays = opt(o, "n");
    Ok(s)
}

/// A review as the oracle writes it: `pierJson`.
pub fn json(r: &Review) -> Value {
    let mut o = Map::new();
    put(&mut o, "C", r.cpp_required);
    put(&mut o, "shortC", r.cpp_short);
    put(&mut o, "overC", r.cpp_over);
    put(&mut o, "C2", r.cpp2_required);
    put(&mut o, "shortC2", r.cpp2_short);
    put(&mut o, "overC2", r.cpp2_over);
    put(&mut o, "EI", Some(r.ei_required));
    put(&mut o, "shortEI", Some(r.ei_short));
    put(&mut o, "overEI", Some(r.ei_over));
    put(&mut o, "owed", Some(r.owed));
    Value::Object(o)
}

/// The result of a request.
pub fn run(j: &Value) -> Result<Value, Refused> {
    Ok(json(&slip(j)?.review()?))
}
