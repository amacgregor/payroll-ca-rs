"""Write docs/field-reference.md, and put each field's name in lean-payroll-ca in its doc comment.

    python3 scripts/field_reference.py ../lean-payroll-ca

The table below is the one place that pairs a field of this crate with its name in the spec. That name is the
symbol of T4127 or TP-1015.F where the guide has one. The script stops if the spec has a request field that
is not here, or if a public field of the crate is not here.
"""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent.parent
spec = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else root.parent / "lean-payroll-ca").resolve()

# struct -> [(field, the spec's names)]
REQUEST = {
    "Request": [
        ("place", ["province"]), ("pay_periods", ["P"]), ("period_number", ["n"]), ("pay", ["I", "G"]),
        ("pensionable_pay", ["PI"]), ("insurable_pay", ["IE"]), ("qpip_eligible_pay", ["IP"]), ("whole_pay", ["GROSS"]),
        ("cash_pay", ["CASH"]), ("federal_claim", ["TC"]), ("provincial_claim", ["TCP"]),
        ("formula_claims", ["formulaClaims"]), ("pension_contributions", ["F"]), ("support_payments", ["F2"]),
        ("union_dues", ["U1"]), ("additional_tax", ["L"]), ("extras", []), ("pensionable_months", ["PM"]),
        ("pensionable_ytd", ["PIYTD"]), ("cpp_ytd", ["D"]), ("cpp2_ytd", ["D2"]), ("ei_ytd", ["D1"]),
        ("insurable_ytd", ["IEYTD"]), ("qpip_ytd", ["QPIPYTD"]), ("moved", []), ("other_plan_cpp_ytd", ["DT"]),
        ("other_plan_cpp2_ytd", ["D2T"]), ("cpp_exempt", ["CPPX"]), ("ei_exempt", ["EIX"]), ("qpip_exempt", ["QPIPX"]),
        ("pension_income", ["PENSION"]), ("lump_sum", []), ("last_regular_pay", ["LASTI"]), ("earlier_lump_sums", ["B1"]),
        ("earlier_lump_deductions", ["F4"]), ("earlier_lump_additional_cpp", ["F5BYTD"]), ("varies", ["option2"]),
        ("commission", []), ("quebec", []), ("employer", []), ("territorial_pay", ["PTPAY"]),
    ],
    "Lump": [("amount", ["B", "RETRO"]), ("deductions", ["F3"]), ("retro_periods", ["RETRON"])],
    "Varies": [
        ("pay_ytd", ["IYTD"]), ("periods_total", ["NTOTAL"]), ("pension_contributions_ytd", ["FYTD"]),
        ("support_payments_ytd", ["F2YTD"]), ("additional_cpp_ytd", ["F5AYTD"]), ("union_dues_ytd", ["U1YTD"]),
        ("tax_ytd", ["M"]), ("lump_tax_ytd", ["M1"]), ("pensionable_ytd", ["PEYTD"]), ("insurable_ytd", ["IEYTD"]),
        ("qpip_eligible_ytd", ["IPYTD"]),
    ],
    "Commission": [
        ("annual_remuneration", ["I1"]), ("annual_expenses", ["E"]), ("days_since_last", ["N"]),
        ("annual_pension_contributions", ["FA"]), ("annual_pensionable", ["PI1"]), ("annual_insurable", ["IE1"]),
        ("annual_qpip_eligible", ["IP1"]), ("annual_whole", ["GROSS1"]),
    ],
    "Extras": [
        ("northern_residents_deduction", ["HD"]), ("other_deductions", ["F1"]), ("federal_credits", ["K3"]),
        ("provincial_credits", ["K3P"]), ("federal_fund_shares", ["FUND"]), ("provincial_fund_shares", ["FUNDP"]),
        ("dependants", ["DEPENDANTS"]),
    ],
    "QuebecOnly": [
        ("claim", ["QE"]), ("fund_shares", ["QQ"]), ("additional_tax", ["QL"]), ("annual_deductions", ["QJ"]),
        ("authorized_credits", ["QK1"]), ("pension_contributions", ["QF"]), ("taxable_pay", ["QI"]),
        ("periods_left", ["PR"]), ("accrued_pay", ["G1"]), ("accrued_deductions", ["QF1"]),
        ("accrued_workers_deduction", ["H1"]), ("accrued_additional_qpp", ["CSA1"]), ("pay_ytd", ["QIYTD"]),
        ("deductions_ytd", ["QFYTD"]), ("additional_qpp_ytd", ["CSAYTD"]), ("tax_ytd", ["QM"]), ("commission", ["COM"]),
        ("commission_percent", ["COMPCT"]),
    ],
    "EmployerOnly": [
        ("ei_multiple", ["ER"]), ("qpip_ytd", ["QPIPRYTD"]), ("health_fund", ["HSFPAYROLL", "HSFSECTOR"]),
        ("health_fund_pay", ["HSFPAY"]), ("health_fund_relief", ["HSFEXEMPT"]), ("workers_comp_rate", ["WCBRATE"]),
        ("workers_comp_pay", ["WCBPAY"]), ("workers_comp_ytd", ["WCBYTD"]), ("workers_comp_maximum", ["WCBMAX"]),
    ],
}
RESULT = {
    "PayResult": [
        ("tax", ["tax"]), ("lump_tax", ["bonusTax"]), ("federal_tax", ["fedTax"]), ("provincial_tax", ["provTax"]),
        ("federal_lump_tax", ["fedBonus"]), ("provincial_lump_tax", ["provBonus"]), ("cpp", ["C"]), ("cpp2", ["C2"]),
        ("ei", ["EI"]), ("qpip", ["QPIP"]), ("employer_cpp", ["employerC"]), ("employer_cpp2", ["employerC2"]),
        ("employer_ei", ["employerEI"]), ("employer_qpip", ["employerQPIP"]), ("health_fund", ["HSFRATE", "HSF"]),
        ("workers_comp", ["WCBBASE", "WCB"]), ("territorial_tax", ["payrollTax"]), ("net_pay", ["netPay"]),
    ],
}
# Where the caller reaches each struct.
PATH = {"Request": "", "Lump": "lump_sum.", "Varies": "varies.", "Commission": "commission.", "Extras": "extras.",
        "QuebecOnly": "quebec.", "EmployerOnly": "employer.", "PayResult": ""}
# Request fields of the spec that this crate has in another form.
ELSEWHERE = {
    "edition": "`Edition::named`, then pass the edition to `calculate`",
    "date": "`Edition::for_date`, then pass the edition to `calculate`",
    "rules": "Not in this crate, which has the published rules only",
}
TITLE = {"Request": "The pay", "Lump": "A bonus or a retroactive increase: `lump_sum`", "Varies": "Pay that varies: `varies`",
         "Commission": "A commission with Form TD1X: `commission`", "Extras": "Less common deductions and credits: `extras`",
         "QuebecOnly": "Quebec only: `quebec`", "EmployerOnly": "The employer's share: `employer`"}


def descriptions(name):
    """Every `properties` entry of a schema, wherever it is."""
    found = {}

    def walk(x):
        if isinstance(x, dict):
            for k, v in x.get("properties", {}).items():
                if isinstance(v, dict) and "description" in v:
                    found.setdefault(k, v["description"])
            for v in x.values():
                walk(v)
        elif isinstance(x, list):
            for v in x:
                walk(v)

    schema = json.loads((spec / "schema" / name).read_text())
    walk(schema)
    return found, set(schema.get("properties", {}))


request, request_keys = descriptions("request.schema.json")
result, _ = descriptions("result.schema.json")

used = {k for fields in REQUEST.values() for _, ks in fields for k in ks} | set(ELSEWHERE)
if request_keys - used:
    raise SystemExit(f"the spec has request fields that are not in this script: {sorted(request_keys - used)}")
if used - request_keys:
    raise SystemExit(f"this script has request fields that the spec does not: {sorted(used - request_keys)}")

# The doc comments.
SUFFIX = re.compile(r"\s*(?:Spec|T4127|TP-1015\.F): [^.]*(?:\.[^ ][^.]*)*\.$")
for file in ["src/payroll.rs", "src/rules/extras.rs"]:
    lines = (root / file).read_text().split("\n")
    struct, seen = None, {}
    for i, line in enumerate(lines):
        m = re.match(r"pub struct (\w+)", line)
        if m:
            struct = m.group(1)
        elif line.startswith("}"):
            struct = None
        m = re.match(r"    pub (\w+):", line)
        table = REQUEST.get(struct) or RESULT.get(struct)
        if not (m and table):
            continue
        field = m.group(1)
        keys = dict(table).get(field)
        if keys is None:
            raise SystemExit(f"{struct}.{field} is not in this script")
        seen.setdefault(struct, set()).add(field)
        doc = SUFFIX.sub("", lines[i - 1].rstrip())
        if not doc.strip().startswith("///"):
            raise SystemExit(f"{struct}.{field} has no doc comment")
        if keys:
            doc += " Spec: " + " or ".join(f"`{k}`" for k in keys) + "."
        lines[i - 1] = doc
    for struct, fields in seen.items():
        missing = {f for f, _ in (REQUEST.get(struct) or RESULT[struct])} - fields
        if missing:
            raise SystemExit(f"this script has fields that {struct} does not: {sorted(missing)}")
    (root / file).write_text("\n".join(lines))

# The reference.
out = [
    "# Field reference",
    "",
    "Every field of a request and of a result, with its name in",
    "[lean-payroll-ca](https://github.com/amacgregor/lean-payroll-ca). That name is the symbol of CRA's T4127 or Revenu",
    "Québec's TP-1015.F where the guide has one, and it is the key in the test cases. `Q` in front of a symbol is for",
    "Quebec's own one: `QE` is `E` in TP-1015.F.",
    "",
    "`scripts/field_reference.py` writes this file from `schema/` in lean-payroll-ca. Do not edit it.",
    "",
    "Money is in cents. A field that is `Option` has a default, which its description gives.",
    "",
    "## The request",
]
for struct, fields in REQUEST.items():
    out += ["", f"### {TITLE[struct]}", "", "| Field | Builder method | Spec | What it is |", "|---|---|---|---|"]
    for field, keys in fields:
        if not keys:
            continue
        what = " ".join(dict.fromkeys(request[k] for k in keys))
        out.append(f"| `{PATH[struct]}{field}` | BUILDER:{struct}.{field} | {', '.join(f'`{k}`' for k in keys)} | {what} |")
out += ["", "### In another form", "", "| Spec | Here |", "|---|---|"]
out += [f"| `{k}` | {v} |" for k, v in ELSEWHERE.items()]
out += ["", "## The result", "", "| Field | Spec | What it is |", "|---|---|---|"]
for field, keys in RESULT["PayResult"]:
    what = " ".join(dict.fromkeys(result.get(k, "") for k in keys)).strip()
    out.append(f"| `{field}` | {', '.join(f'`{k}`' for k in keys)} | {what} |")
out += ["", "The spec's oracle also reports the steps between, such as `A`, `T1` and `K2`. This crate does not.", ""]

# The builder method that sets each field, read from src/builder.rs.
builder = (root / "src/builder.rs").read_text()
method = {}
for m in re.finditer(r"(\w+) => ([\w.]+) = \w+;", builder):
    method[m.group(2)] = m.group(1)
for m in re.finditer(r"pub fn (\w+)\(mut self[^)]*\) -> Self \{(.*?)\n    \}", builder, re.S):
    for f in re.findall(r"self\.request\.([\w.]+?)(?:\.get_or_insert_with\(\w+::default\)\.(\w+))? = ", m.group(2)):
        method.setdefault(".".join(x for x in f if x), m.group(1))
method.update({"place": "salary, commission", "pay_periods": "salary, quebec_periods", "pay": "salary, commission",
               "lump_sum.amount": "bonus, retroactive", "varies.pay_ytd": "varies", "commission.annual_remuneration": "commission",
               "commission.annual_expenses": "commission", "varies": "varies"})
GROUP = {"Varies": "varies", "Commission": "commission", "Extras": "extras", "QuebecOnly": "quebec", "EmployerOnly": "employer"}
text = "\n".join(out)


def fill(m):
    struct, field = m.group(1), m.group(2)
    names = method.get(PATH[struct] + field) or (GROUP.get(struct) if struct in GROUP else None)
    return ", ".join(f"`{n.strip()}`" for n in names.split(",")) if names else "set the field"


text = re.sub(r"BUILDER:(\w+)\.(\w+)", fill, text)

# The year-end and yearly surfaces. `scripts/names/<module>.json` pairs each public field with its names in the
# spec: struct -> [[field, [the spec's names], "request" or "result"]]. What each field is comes from its doc comment.
SURFACES = [
    ("slips", "T4 and RL-1 slips", ["t4-request"], "src/slips.rs src/rules/pension.rs"),
    ("review", "The CRA's yearly review", ["pier-request"], "src/review.rs"),
    ("summary", "The T4 Summary and the RL-1 summary", ["t4-summary-request", "rl1-summary-request"], "src/summary.rs"),
    ("payroll_tax", "Yearly payroll taxes on employers", ["payroll-tax-request", "territorial-request"], "src/payroll_tax.rs"),
    ("clergy", "The clergy residence deduction", ["clergy-request"], "src/clergy.rs"),
    ("pension", "Past service pension adjustments", ["pspa-request"], "src/pension.rs"),
]


def members(source, struct):
    """The doc comment of each field of a struct, or of each variant of an enum."""
    m = re.search(r"pub (?:struct|enum) " + struct + r"\b[^{]*\{(.*?)\n\}", source, re.S)
    if not m:
        return None
    found = {}
    for d in re.finditer(r"((?:[ \t]*///[^\n]*\n)+)[ \t]*(?:pub )?(\w+)", m.group(1)):
        found[d.group(2)] = " ".join(line.strip()[3:].strip() for line in d.group(1).strip().splitlines())
    return found


def keys_of(schema):
    """Every property name in a schema, at any depth."""
    found = set()
    if isinstance(schema, dict):
        found |= set(schema.get("properties", {}))
        for v in schema.values():
            found |= keys_of(v)
    elif isinstance(schema, list):
        for v in schema:
            found |= keys_of(v)
    return found


# Keys that a lookup by code covers, and are not fields.
BY_CODE = {"codes", "boxes", "O", "rl1Codes"}
rows = 0
more = ["", "## Year-end and yearly work", "", "These are in their own modules. What each field is comes from its doc comment."]
for module, title, schemas, sources in SURFACES:
    names = json.loads((root / f"scripts/names/{module}.json").read_text())
    source = "\n".join((root / f).read_text() for f in sources.split())
    spec_keys = set()
    for n in schemas:
        schema = json.loads((spec / f"schema/{n}.schema.json").read_text())
        for k, v in schema.get("properties", {}).items():
            spec_keys.add(k)
            if k not in BY_CODE:
                spec_keys |= {x for x in keys_of(v) if not re.fullmatch(r"[A-Z0-9-]{1,4}", x) or k in ("plans",)}
    used = {k for fields in names.values() for _, keys, _ in fields for k in keys}
    missing = sorted(k for k in spec_keys if k not in used and k not in BY_CODE)
    if missing:
        sys.exit(f"{module}: the spec has {missing} and scripts/names/{module}.json does not")
    more += ["", f"### {title}", "", f"Module `{module}`."]
    for struct, fields in names.items():
        docs = members(source, struct)
        if docs is None:
            sys.exit(f"{module}: no public struct or enum {struct} in {sources}")
        more += ["", f"#### `{struct}`", "", "| Field | Spec | What it is |", "|---|---|---|"]
        for field, keys, _ in fields:
            if "," in field:
                # The variants of an enum, which stand for one key of the spec.
                parts = [x.strip() for x in field.split(",")]
                if any(x not in docs for x in parts):
                    sys.exit(f"{module}: {struct} has no documented variant among {parts}")
                more.append(f"| {', '.join(f'`{x}`' for x in parts)} | {', '.join(f'`{k}`' for k in keys)} | One variant for each value. |")
                rows += 1
                continue
            if field not in docs:
                sys.exit(f"{module}: {struct} has no documented member {field}")
            what = re.sub(r"\s*Spec:.*$", "", docs[field]).replace("|", "\\|")
            for k in keys:
                if f"`{k}`" not in docs[field].split("Spec:")[-1] or "Spec:" not in docs[field]:
                    sys.exit(f"{module}: the doc comment of {struct}.{field} does not end with Spec: `{k}`")
            more.append(f"| `{field}` | {', '.join(f'`{k}`' for k in keys)} | {what} |")
            rows += 1
text = text.rstrip("\n") + "\n" + "\n".join(more) + "\n"

(root / "docs").mkdir(exist_ok=True)
(root / "docs/field-reference.md").write_text(text)
print(f"{rows} names of the year-end and yearly surfaces")
print(f"{sum(len(k) for f in REQUEST.values() for _, k in f)} request names and {len(RESULT['PayResult'])} result fields")
