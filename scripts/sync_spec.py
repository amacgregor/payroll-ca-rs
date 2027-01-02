"""Write src/data/amounts.rs from lean-payroll-ca's vectors/amounts.json, and update spec-lock.json.

    python3 scripts/sync_spec.py ../lean-payroll-ca
"""
import json
import pathlib
import subprocess
import sys

root = pathlib.Path(__file__).resolve().parent.parent
spec = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else root.parent / "lean-payroll-ca").resolve()
a = json.loads((spec / "vectors/amounts.json").read_text())
PROVINCES = ["AB", "BC", "MB", "NB", "NL", "NS", "NT", "NU", "ON", "PE", "SK", "YT"]


def n(x):
    """An integer with `_` between thousands."""
    if not isinstance(x, int) or isinstance(x, bool):
        raise SystemExit(f"not an integer: {x!r}")
    return f"{x:_}"


def b(x):
    if not isinstance(x, bool):
        raise SystemExit(f"not true or false: {x!r}")
    return "true" if x else "false"


def take(d, *keys):
    """The values of `keys`, and an error if `d` has any other key: a new field must not be skipped."""
    extra = set(d) - set(keys)
    if extra or set(keys) - set(d):
        raise SystemExit(f"keys differ: extra {sorted(extra)}, missing {sorted(set(keys) - set(d))}")
    return [d[k] for k in keys]


def table(rows, boundary):
    """`boundary` is not in amounts.json. Its schema says T4127's tables and Quebec's differ."""
    out = []
    for r in rows:
        t, rate, k = take(r, "threshold", "rate", "k")
        out.append(f"Bracket {{ threshold: {n(t)}, rate: {n(rate)}, k: {n(k)} }}")
    return "Table(&[" + ", ".join(out) + f"], Boundary::{boundary})"


def rule(r):
    kind = r["kind"]
    if kind == "plain":
        take(r, "kind")
        return "ProvRule::Plain"
    if kind == "yukon":
        take(r, "kind")
        return "ProvRule::Yukon"
    if kind == "alberta":
        _, floor, num, den = take(r, "kind", "creditFloor", "creditRateNum", "creditRateDen")
        return f"ProvRule::Alberta {{ credit_floor: {n(floor)}, rate_num: {n(num)}, rate_den: {n(den)} }}"
    if kind == "ontario":
        _, s1, s2, base, dep = take(r, "kind", "surtax1", "surtax2", "reductionBase", "dependant")
        return f"ProvRule::Ontario {{ surtax1: {n(s1)}, surtax2: {n(s2)}, reduction_base: {n(base)}, dependant: {n(dep)} }}"
    if kind == "bc":
        _, base, start, end, rate = take(r, "kind", "reductionBase", "reductionStart", "reductionEnd", "reductionRate")
        return (f"ProvRule::Bc {{ reduction_base: {n(base)}, reduction_start: {n(start)}, "
                f"reduction_end: {n(end)}, reduction_rate: {n(rate)} }}")
    raise SystemExit(f"unknown rule {kind}")


def claim(c):
    kind = c["kind"]
    if kind == "fixed":
        take(c, "kind")
        return "ClaimRule::Fixed"
    if kind == "federal":
        take(c, "kind")
        return "ClaimRule::Federal"
    if kind == "slide":
        _, floor, start, stop = take(c, "kind", "floor", "start", "stop")
        return f"ClaimRule::Slide {{ floor: {n(floor)}, start: {n(start)}, stop: {n(stop)} }}"
    raise SystemExit(f"unknown claim {kind}")


def fields(pairs, indent):
    return "".join(f"{' ' * indent}{k}: {v},\n" for k, v in pairs)


def edition(e):
    # `pdoc` is what CRA's calculator does. This crate has the published rules only.
    name, effective, floor, fed, cpp, ei, q, provinces, _ = take(
        e, "edition", "effective", "creditFloor", "fed", "cpp", "ei", "quebec", "provinces", "pdoc")
    y, m, d = (int(x) for x in effective.split("-"))
    brackets, bpa_max, bpa_min, bpa_start, bpa_end, cea = take(fed, "brackets", "bpaMax", "bpaMin", "bpaStart", "bpaEnd", "cea")
    out = f"    Edition {{\n        id: \"{name}\",\n        effective: ({y}, {m}, {d}),\n        credit_floor: {b(floor)},\n"
    out += "        fed: FederalParams {\n" + fields([("brackets", table(brackets, "StartsBracket")), ("bpa_max", n(bpa_max)), ("bpa_min", n(bpa_min)),
                                                      ("bpa_start", n(bpa_start)), ("bpa_end", n(bpa_end)), ("cea", n(cea))], 12) + "        },\n"
    keys = ["ympe", "exemption", "rate", "baseRate", "maxTotal", "maxBase", "yampe", "rate2", "max2"]
    names = ["ympe", "exemption", "rate", "base_rate", "max_total", "max_base", "yampe", "rate2", "max2"]
    out += "        cpp: CppParams {\n" + fields(list(zip(names, map(n, take(cpp, *keys)))) + [("min_cent", "false")], 12) + "        },\n"
    mi, rate, mp = take(ei, "maxInsurable", "rate", "maxPremium")
    out += f"        ei: EiParams {{ max_insurable: {n(mi)}, rate: {n(rate)}, max_premium: {n(mp)}, min_cent: false }},\n"
    keys = ["qppRate", "qppBaseRate", "qppMaxTotal", "qppMaxBase", "eiRate", "eiMaxPremium", "qpipMaxInsurable", "qpipRatePer100000",
            "qpipMaxPremium", "qpipEmployerRatePer100000", "qpipEmployerMax", "hsf", "abatementPer1000", "brackets", "basicAmount",
            "workersMax", "workersByPeriod"]
    v = dict(zip(keys, take(q, *keys)))
    upper, base, slope, pbase, pslope, public = take(v["hsf"], "upper", "base", "slope", "primaryBase", "primarySlope", "publicRate")
    hsf = (f"HsfParams {{ upper: {n(upper)}, base: {n(base)}, slope: {n(slope)}, primary_base: {n(pbase)}, "
           f"primary_slope: {n(pslope)}, public_rate: {n(public)} }}")
    out += "        quebec: QuebecParams {\n" + fields([
        ("qpp_rate", n(v["qppRate"])), ("qpp_base_rate", n(v["qppBaseRate"])), ("qpp_max_total", n(v["qppMaxTotal"])),
        ("qpp_max_base", n(v["qppMaxBase"])), ("ei_rate", n(v["eiRate"])), ("ei_max_premium", n(v["eiMaxPremium"])),
        ("qpip_max_insurable", n(v["qpipMaxInsurable"])), ("qpip_rate", n(v["qpipRatePer100000"])),
        ("qpip_max_premium", n(v["qpipMaxPremium"])), ("qpip_employer_rate", n(v["qpipEmployerRatePer100000"])),
        ("qpip_employer_max", n(v["qpipEmployerMax"])), ("hsf", hsf), ("abatement", n(v["abatementPer1000"])),
        ("brackets", table(v["brackets"], "EndsBracket")), ("basic_amount", n(v["basicAmount"])), ("workers_max", n(v["workersMax"])),
        ("workers_by_period", b(v["workersByPeriod"]))], 12) + "        },\n"
    take(provinces, *PROVINCES)
    out += "        provinces: [\n"
    for p in PROVINCES:
        br, basic, r, c = take(provinces[p], "brackets", "basicAmount", "rule", "claim")
        out += f"            // {p}\n            ProvinceParams {{\n" + fields(
            [("brackets", table(br, "StartsBracket")), ("basic_amount", n(basic)), ("rule", rule(r)), ("claim", claim(c))], 16) + "            },\n"
    return out + "        ],\n    },\n"


take(a, "workersComp", "territorialRate", "specVersion", "payrollTaxes", "editions", "benefitLimits")
out = ["// Generated by scripts/sync_spec.py from lean-payroll-ca's vectors/amounts.json. Do not edit.",
       "#![allow(clippy::unreadable_literal)]", "",
       "//! The amounts of every edition on file.", "",
       "use crate::params::*;", "use crate::rules::payroll_tax::{Amounts, Flat, Notch, Ontario};", "",
       "/// The `specVersion` of the amounts.",
       f"pub const SPEC_VERSION: &str = \"{a['specVersion']}\";", "",
       "/// The rate of the payroll tax of the Northwest Territories and Nunavut, in basis points.",
       f"pub const TERRITORIAL_RATE: i64 = {n(a['territorialRate'])};", "",
       "/// Every edition on file, oldest first.",
       f"pub static EDITIONS: [Edition; {len(a['editions'])}] = [", "".join(edition(e) for e in a["editions"]).rstrip("\n"), "];", "",
       "/// The most that workers' compensation counts for one worker in a year: the year, then the",
       "/// amount for each of the twelve provinces in the order of [`Province::ALL`], then Quebec's.",
       f"pub static WORKERS_COMP: [(i32, [i64; 12], i64); {len(a['workersComp'])}] = ["]
for w in a["workersComp"]:
    vals = take(w, "year", *PROVINCES, "QC")
    out.append(f"    ({vals[0]}, [{', '.join(n(x) for x in vals[1:13])}], {n(vals[13])}),")
out += ["];", ""]


def notch(x):
    exemption, top, notch_rate, rate = take(x, "exemption", "top", "notchRate", "rate")
    return f"Notch {{ exemption: {n(exemption)}, top: {n(top)}, notch_rate: {n(notch_rate)}, rate: {n(rate)} }}"


out += ["/// The yearly payroll taxes on employers, for each year on file. Money is in cents, and rates are in",
        "/// thousandths of a percent.",
        f"pub(crate) static PAYROLL_TAXES: [(i32, Amounts); {len(a['payrollTaxes'])}] = ["]
for t in a["payrollTaxes"]:
    year, on, bc, bc_charity, mb, nl = take(t, "year", "ON", "BC", "BCcharity", "MB", "NL")
    exemption, limit, tiers, rate = take(on, "exemption", "limit", "tiers", "rate")
    tiers = ", ".join("({}, {})".format(*map(n, take(x, "upTo", "rate"))) for x in tiers)
    nl_exemption, nl_rate = take(nl, "exemption", "rate")
    out += [f"    ({year}, Amounts {{",
            f"        on: Ontario {{ exemption: {n(exemption)}, limit: {n(limit)}, tiers: &[{tiers}], rate: {n(rate)} }},",
            f"        bc: {notch(bc)},", f"        bc_charity: {notch(bc_charity)},", f"        mb: {notch(mb)},",
            f"        nl: Flat {{ exemption: {n(nl_exemption)}, rate: {n(nl_rate)} }},", "    }),"]
out += ["];", ""]
(root / "src/data").mkdir(exist_ok=True)
(root / "src/data/amounts.rs").write_text("\n".join(out))
(root / "src/data/mod.rs").write_text("//! Amounts generated from lean-payroll-ca.\n\nmod amounts;\n\npub use amounts::*;\n")

lock = json.loads((root / "spec-lock.json").read_text())
lock["specVersion"] = a["specVersion"]
tag = "v" + a["specVersion"]
commit = subprocess.run(["git", "-C", str(spec), "rev-parse", f"{tag}^{{commit}}"], capture_output=True, text=True)
if commit.returncode == 0:
    lock["tag"], lock["commit"] = tag, commit.stdout.strip()
else:
    print(f"no tag {tag} in {spec}: spec-lock.json keeps its tag and commit", file=sys.stderr)
(root / "spec-lock.json").write_text(json.dumps(lock, indent=2) + "\n")
subprocess.run(["rustfmt", "--edition", "2021", str(root / "src/data/amounts.rs")], check=False)
print(len(a["editions"]), "editions, specVersion", a["specVersion"])
