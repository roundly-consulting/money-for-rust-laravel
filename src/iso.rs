//! The bundled ISO 4217 table: every active currency with a defined minor unit, generated from
//! the PHP twin's `resources/data/iso4217.php` (SIX ISO 4217 List One, CLDR `en` symbols).
//! Pinned against `tests/goldens/contract/iso4217.json`; never edit by hand.

use crate::currency::{Currency, IsoRow};

/// UAE Dirham (AED).
pub const AED: Currency = Currency::iso_row(&IsoRow {
    code: "AED",
    numeric: 784,
    exponent: 2,
    name: "UAE Dirham",
    symbol: None,
});
/// Afghani (AFN).
pub const AFN: Currency = Currency::iso_row(&IsoRow {
    code: "AFN",
    numeric: 971,
    exponent: 2,
    name: "Afghani",
    symbol: None,
});
/// Lek (ALL).
pub const ALL: Currency = Currency::iso_row(&IsoRow {
    code: "ALL",
    numeric: 8,
    exponent: 2,
    name: "Lek",
    symbol: None,
});
/// Armenian Dram (AMD).
pub const AMD: Currency = Currency::iso_row(&IsoRow {
    code: "AMD",
    numeric: 51,
    exponent: 2,
    name: "Armenian Dram",
    symbol: None,
});
/// Kwanza (AOA).
pub const AOA: Currency = Currency::iso_row(&IsoRow {
    code: "AOA",
    numeric: 973,
    exponent: 2,
    name: "Kwanza",
    symbol: None,
});
/// Argentine Peso (ARS).
pub const ARS: Currency = Currency::iso_row(&IsoRow {
    code: "ARS",
    numeric: 32,
    exponent: 2,
    name: "Argentine Peso",
    symbol: None,
});
/// Australian Dollar (AUD).
pub const AUD: Currency = Currency::iso_row(&IsoRow {
    code: "AUD",
    numeric: 36,
    exponent: 2,
    name: "Australian Dollar",
    symbol: Some("A$"),
});
/// Aruban Florin (AWG).
pub const AWG: Currency = Currency::iso_row(&IsoRow {
    code: "AWG",
    numeric: 533,
    exponent: 2,
    name: "Aruban Florin",
    symbol: None,
});
/// Azerbaijan Manat (AZN).
pub const AZN: Currency = Currency::iso_row(&IsoRow {
    code: "AZN",
    numeric: 944,
    exponent: 2,
    name: "Azerbaijan Manat",
    symbol: None,
});
/// Convertible Mark (BAM).
pub const BAM: Currency = Currency::iso_row(&IsoRow {
    code: "BAM",
    numeric: 977,
    exponent: 2,
    name: "Convertible Mark",
    symbol: None,
});
/// Barbados Dollar (BBD).
pub const BBD: Currency = Currency::iso_row(&IsoRow {
    code: "BBD",
    numeric: 52,
    exponent: 2,
    name: "Barbados Dollar",
    symbol: None,
});
/// Taka (BDT).
pub const BDT: Currency = Currency::iso_row(&IsoRow {
    code: "BDT",
    numeric: 50,
    exponent: 2,
    name: "Taka",
    symbol: None,
});
/// Bahraini Dinar (BHD).
pub const BHD: Currency = Currency::iso_row(&IsoRow {
    code: "BHD",
    numeric: 48,
    exponent: 3,
    name: "Bahraini Dinar",
    symbol: None,
});
/// Burundi Franc (BIF).
pub const BIF: Currency = Currency::iso_row(&IsoRow {
    code: "BIF",
    numeric: 108,
    exponent: 0,
    name: "Burundi Franc",
    symbol: None,
});
/// Bermudian Dollar (BMD).
pub const BMD: Currency = Currency::iso_row(&IsoRow {
    code: "BMD",
    numeric: 60,
    exponent: 2,
    name: "Bermudian Dollar",
    symbol: None,
});
/// Brunei Dollar (BND).
pub const BND: Currency = Currency::iso_row(&IsoRow {
    code: "BND",
    numeric: 96,
    exponent: 2,
    name: "Brunei Dollar",
    symbol: None,
});
/// Boliviano (BOB).
pub const BOB: Currency = Currency::iso_row(&IsoRow {
    code: "BOB",
    numeric: 68,
    exponent: 2,
    name: "Boliviano",
    symbol: None,
});
/// Mvdol (BOV).
pub const BOV: Currency = Currency::iso_row(&IsoRow {
    code: "BOV",
    numeric: 984,
    exponent: 2,
    name: "Mvdol",
    symbol: None,
});
/// Brazilian Real (BRL).
pub const BRL: Currency = Currency::iso_row(&IsoRow {
    code: "BRL",
    numeric: 986,
    exponent: 2,
    name: "Brazilian Real",
    symbol: Some("R$"),
});
/// Bahamian Dollar (BSD).
pub const BSD: Currency = Currency::iso_row(&IsoRow {
    code: "BSD",
    numeric: 44,
    exponent: 2,
    name: "Bahamian Dollar",
    symbol: None,
});
/// Ngultrum (BTN).
pub const BTN: Currency = Currency::iso_row(&IsoRow {
    code: "BTN",
    numeric: 64,
    exponent: 2,
    name: "Ngultrum",
    symbol: None,
});
/// Pula (BWP).
pub const BWP: Currency = Currency::iso_row(&IsoRow {
    code: "BWP",
    numeric: 72,
    exponent: 2,
    name: "Pula",
    symbol: None,
});
/// Belarusian Ruble (BYN).
pub const BYN: Currency = Currency::iso_row(&IsoRow {
    code: "BYN",
    numeric: 933,
    exponent: 2,
    name: "Belarusian Ruble",
    symbol: None,
});
/// Belize Dollar (BZD).
pub const BZD: Currency = Currency::iso_row(&IsoRow {
    code: "BZD",
    numeric: 84,
    exponent: 2,
    name: "Belize Dollar",
    symbol: None,
});
/// Canadian Dollar (CAD).
pub const CAD: Currency = Currency::iso_row(&IsoRow {
    code: "CAD",
    numeric: 124,
    exponent: 2,
    name: "Canadian Dollar",
    symbol: Some("CA$"),
});
/// Congolese Franc (CDF).
pub const CDF: Currency = Currency::iso_row(&IsoRow {
    code: "CDF",
    numeric: 976,
    exponent: 2,
    name: "Congolese Franc",
    symbol: None,
});
/// WIR Euro (CHE).
pub const CHE: Currency = Currency::iso_row(&IsoRow {
    code: "CHE",
    numeric: 947,
    exponent: 2,
    name: "WIR Euro",
    symbol: None,
});
/// Swiss Franc (CHF).
pub const CHF: Currency = Currency::iso_row(&IsoRow {
    code: "CHF",
    numeric: 756,
    exponent: 2,
    name: "Swiss Franc",
    symbol: None,
});
/// WIR Franc (CHW).
pub const CHW: Currency = Currency::iso_row(&IsoRow {
    code: "CHW",
    numeric: 948,
    exponent: 2,
    name: "WIR Franc",
    symbol: None,
});
/// Unidad de Fomento (CLF).
pub const CLF: Currency = Currency::iso_row(&IsoRow {
    code: "CLF",
    numeric: 990,
    exponent: 4,
    name: "Unidad de Fomento",
    symbol: None,
});
/// Chilean Peso (CLP).
pub const CLP: Currency = Currency::iso_row(&IsoRow {
    code: "CLP",
    numeric: 152,
    exponent: 0,
    name: "Chilean Peso",
    symbol: None,
});
/// Yuan Renminbi (CNY).
pub const CNY: Currency = Currency::iso_row(&IsoRow {
    code: "CNY",
    numeric: 156,
    exponent: 2,
    name: "Yuan Renminbi",
    symbol: Some("CN¥"),
});
/// Colombian Peso (COP).
pub const COP: Currency = Currency::iso_row(&IsoRow {
    code: "COP",
    numeric: 170,
    exponent: 2,
    name: "Colombian Peso",
    symbol: None,
});
/// Unidad de Valor Real (COU).
pub const COU: Currency = Currency::iso_row(&IsoRow {
    code: "COU",
    numeric: 970,
    exponent: 2,
    name: "Unidad de Valor Real",
    symbol: None,
});
/// Costa Rican Colon (CRC).
pub const CRC: Currency = Currency::iso_row(&IsoRow {
    code: "CRC",
    numeric: 188,
    exponent: 2,
    name: "Costa Rican Colon",
    symbol: None,
});
/// Cuban Peso (CUP).
pub const CUP: Currency = Currency::iso_row(&IsoRow {
    code: "CUP",
    numeric: 192,
    exponent: 2,
    name: "Cuban Peso",
    symbol: None,
});
/// Cabo Verde Escudo (CVE).
pub const CVE: Currency = Currency::iso_row(&IsoRow {
    code: "CVE",
    numeric: 132,
    exponent: 2,
    name: "Cabo Verde Escudo",
    symbol: None,
});
/// Czech Koruna (CZK).
pub const CZK: Currency = Currency::iso_row(&IsoRow {
    code: "CZK",
    numeric: 203,
    exponent: 2,
    name: "Czech Koruna",
    symbol: None,
});
/// Djibouti Franc (DJF).
pub const DJF: Currency = Currency::iso_row(&IsoRow {
    code: "DJF",
    numeric: 262,
    exponent: 0,
    name: "Djibouti Franc",
    symbol: None,
});
/// Danish Krone (DKK).
pub const DKK: Currency = Currency::iso_row(&IsoRow {
    code: "DKK",
    numeric: 208,
    exponent: 2,
    name: "Danish Krone",
    symbol: None,
});
/// Dominican Peso (DOP).
pub const DOP: Currency = Currency::iso_row(&IsoRow {
    code: "DOP",
    numeric: 214,
    exponent: 2,
    name: "Dominican Peso",
    symbol: None,
});
/// Algerian Dinar (DZD).
pub const DZD: Currency = Currency::iso_row(&IsoRow {
    code: "DZD",
    numeric: 12,
    exponent: 2,
    name: "Algerian Dinar",
    symbol: None,
});
/// Egyptian Pound (EGP).
pub const EGP: Currency = Currency::iso_row(&IsoRow {
    code: "EGP",
    numeric: 818,
    exponent: 2,
    name: "Egyptian Pound",
    symbol: None,
});
/// Nakfa (ERN).
pub const ERN: Currency = Currency::iso_row(&IsoRow {
    code: "ERN",
    numeric: 232,
    exponent: 2,
    name: "Nakfa",
    symbol: None,
});
/// Ethiopian Birr (ETB).
pub const ETB: Currency = Currency::iso_row(&IsoRow {
    code: "ETB",
    numeric: 230,
    exponent: 2,
    name: "Ethiopian Birr",
    symbol: None,
});
/// Euro (EUR).
pub const EUR: Currency = Currency::iso_row(&IsoRow {
    code: "EUR",
    numeric: 978,
    exponent: 2,
    name: "Euro",
    symbol: Some("€"),
});
/// Fiji Dollar (FJD).
pub const FJD: Currency = Currency::iso_row(&IsoRow {
    code: "FJD",
    numeric: 242,
    exponent: 2,
    name: "Fiji Dollar",
    symbol: None,
});
/// Falkland Islands Pound (FKP).
pub const FKP: Currency = Currency::iso_row(&IsoRow {
    code: "FKP",
    numeric: 238,
    exponent: 2,
    name: "Falkland Islands Pound",
    symbol: None,
});
/// Pound Sterling (GBP).
pub const GBP: Currency = Currency::iso_row(&IsoRow {
    code: "GBP",
    numeric: 826,
    exponent: 2,
    name: "Pound Sterling",
    symbol: Some("£"),
});
/// Lari (GEL).
pub const GEL: Currency = Currency::iso_row(&IsoRow {
    code: "GEL",
    numeric: 981,
    exponent: 2,
    name: "Lari",
    symbol: None,
});
/// Ghana Cedi (GHS).
pub const GHS: Currency = Currency::iso_row(&IsoRow {
    code: "GHS",
    numeric: 936,
    exponent: 2,
    name: "Ghana Cedi",
    symbol: None,
});
/// Gibraltar Pound (GIP).
pub const GIP: Currency = Currency::iso_row(&IsoRow {
    code: "GIP",
    numeric: 292,
    exponent: 2,
    name: "Gibraltar Pound",
    symbol: None,
});
/// Dalasi (GMD).
pub const GMD: Currency = Currency::iso_row(&IsoRow {
    code: "GMD",
    numeric: 270,
    exponent: 2,
    name: "Dalasi",
    symbol: None,
});
/// Guinean Franc (GNF).
pub const GNF: Currency = Currency::iso_row(&IsoRow {
    code: "GNF",
    numeric: 324,
    exponent: 0,
    name: "Guinean Franc",
    symbol: None,
});
/// Quetzal (GTQ).
pub const GTQ: Currency = Currency::iso_row(&IsoRow {
    code: "GTQ",
    numeric: 320,
    exponent: 2,
    name: "Quetzal",
    symbol: None,
});
/// Guyana Dollar (GYD).
pub const GYD: Currency = Currency::iso_row(&IsoRow {
    code: "GYD",
    numeric: 328,
    exponent: 2,
    name: "Guyana Dollar",
    symbol: None,
});
/// Hong Kong Dollar (HKD).
pub const HKD: Currency = Currency::iso_row(&IsoRow {
    code: "HKD",
    numeric: 344,
    exponent: 2,
    name: "Hong Kong Dollar",
    symbol: Some("HK$"),
});
/// Lempira (HNL).
pub const HNL: Currency = Currency::iso_row(&IsoRow {
    code: "HNL",
    numeric: 340,
    exponent: 2,
    name: "Lempira",
    symbol: None,
});
/// Gourde (HTG).
pub const HTG: Currency = Currency::iso_row(&IsoRow {
    code: "HTG",
    numeric: 332,
    exponent: 2,
    name: "Gourde",
    symbol: None,
});
/// Forint (HUF).
pub const HUF: Currency = Currency::iso_row(&IsoRow {
    code: "HUF",
    numeric: 348,
    exponent: 2,
    name: "Forint",
    symbol: None,
});
/// Rupiah (IDR).
pub const IDR: Currency = Currency::iso_row(&IsoRow {
    code: "IDR",
    numeric: 360,
    exponent: 2,
    name: "Rupiah",
    symbol: None,
});
/// New Israeli Sheqel (ILS).
pub const ILS: Currency = Currency::iso_row(&IsoRow {
    code: "ILS",
    numeric: 376,
    exponent: 2,
    name: "New Israeli Sheqel",
    symbol: Some("₪"),
});
/// Indian Rupee (INR).
pub const INR: Currency = Currency::iso_row(&IsoRow {
    code: "INR",
    numeric: 356,
    exponent: 2,
    name: "Indian Rupee",
    symbol: Some("₹"),
});
/// Iraqi Dinar (IQD).
pub const IQD: Currency = Currency::iso_row(&IsoRow {
    code: "IQD",
    numeric: 368,
    exponent: 3,
    name: "Iraqi Dinar",
    symbol: None,
});
/// Iranian Rial (IRR).
pub const IRR: Currency = Currency::iso_row(&IsoRow {
    code: "IRR",
    numeric: 364,
    exponent: 2,
    name: "Iranian Rial",
    symbol: None,
});
/// Iceland Krona (ISK).
pub const ISK: Currency = Currency::iso_row(&IsoRow {
    code: "ISK",
    numeric: 352,
    exponent: 0,
    name: "Iceland Krona",
    symbol: None,
});
/// Jamaican Dollar (JMD).
pub const JMD: Currency = Currency::iso_row(&IsoRow {
    code: "JMD",
    numeric: 388,
    exponent: 2,
    name: "Jamaican Dollar",
    symbol: None,
});
/// Jordanian Dinar (JOD).
pub const JOD: Currency = Currency::iso_row(&IsoRow {
    code: "JOD",
    numeric: 400,
    exponent: 3,
    name: "Jordanian Dinar",
    symbol: None,
});
/// Yen (JPY).
pub const JPY: Currency = Currency::iso_row(&IsoRow {
    code: "JPY",
    numeric: 392,
    exponent: 0,
    name: "Yen",
    symbol: Some("¥"),
});
/// Kenyan Shilling (KES).
pub const KES: Currency = Currency::iso_row(&IsoRow {
    code: "KES",
    numeric: 404,
    exponent: 2,
    name: "Kenyan Shilling",
    symbol: None,
});
/// Som (KGS).
pub const KGS: Currency = Currency::iso_row(&IsoRow {
    code: "KGS",
    numeric: 417,
    exponent: 2,
    name: "Som",
    symbol: None,
});
/// Riel (KHR).
pub const KHR: Currency = Currency::iso_row(&IsoRow {
    code: "KHR",
    numeric: 116,
    exponent: 2,
    name: "Riel",
    symbol: None,
});
/// Comorian Franc (KMF).
pub const KMF: Currency = Currency::iso_row(&IsoRow {
    code: "KMF",
    numeric: 174,
    exponent: 0,
    name: "Comorian Franc",
    symbol: None,
});
/// North Korean Won (KPW).
pub const KPW: Currency = Currency::iso_row(&IsoRow {
    code: "KPW",
    numeric: 408,
    exponent: 2,
    name: "North Korean Won",
    symbol: None,
});
/// Won (KRW).
pub const KRW: Currency = Currency::iso_row(&IsoRow {
    code: "KRW",
    numeric: 410,
    exponent: 0,
    name: "Won",
    symbol: Some("₩"),
});
/// Kuwaiti Dinar (KWD).
pub const KWD: Currency = Currency::iso_row(&IsoRow {
    code: "KWD",
    numeric: 414,
    exponent: 3,
    name: "Kuwaiti Dinar",
    symbol: None,
});
/// Cayman Islands Dollar (KYD).
pub const KYD: Currency = Currency::iso_row(&IsoRow {
    code: "KYD",
    numeric: 136,
    exponent: 2,
    name: "Cayman Islands Dollar",
    symbol: None,
});
/// Tenge (KZT).
pub const KZT: Currency = Currency::iso_row(&IsoRow {
    code: "KZT",
    numeric: 398,
    exponent: 2,
    name: "Tenge",
    symbol: None,
});
/// Lao Kip (LAK).
pub const LAK: Currency = Currency::iso_row(&IsoRow {
    code: "LAK",
    numeric: 418,
    exponent: 2,
    name: "Lao Kip",
    symbol: None,
});
/// Lebanese Pound (LBP).
pub const LBP: Currency = Currency::iso_row(&IsoRow {
    code: "LBP",
    numeric: 422,
    exponent: 2,
    name: "Lebanese Pound",
    symbol: None,
});
/// Sri Lanka Rupee (LKR).
pub const LKR: Currency = Currency::iso_row(&IsoRow {
    code: "LKR",
    numeric: 144,
    exponent: 2,
    name: "Sri Lanka Rupee",
    symbol: None,
});
/// Liberian Dollar (LRD).
pub const LRD: Currency = Currency::iso_row(&IsoRow {
    code: "LRD",
    numeric: 430,
    exponent: 2,
    name: "Liberian Dollar",
    symbol: None,
});
/// Loti (LSL).
pub const LSL: Currency = Currency::iso_row(&IsoRow {
    code: "LSL",
    numeric: 426,
    exponent: 2,
    name: "Loti",
    symbol: None,
});
/// Libyan Dinar (LYD).
pub const LYD: Currency = Currency::iso_row(&IsoRow {
    code: "LYD",
    numeric: 434,
    exponent: 3,
    name: "Libyan Dinar",
    symbol: None,
});
/// Moroccan Dirham (MAD).
pub const MAD: Currency = Currency::iso_row(&IsoRow {
    code: "MAD",
    numeric: 504,
    exponent: 2,
    name: "Moroccan Dirham",
    symbol: None,
});
/// Moldovan Leu (MDL).
pub const MDL: Currency = Currency::iso_row(&IsoRow {
    code: "MDL",
    numeric: 498,
    exponent: 2,
    name: "Moldovan Leu",
    symbol: None,
});
/// Malagasy Ariary (MGA).
pub const MGA: Currency = Currency::iso_row(&IsoRow {
    code: "MGA",
    numeric: 969,
    exponent: 2,
    name: "Malagasy Ariary",
    symbol: None,
});
/// Denar (MKD).
pub const MKD: Currency = Currency::iso_row(&IsoRow {
    code: "MKD",
    numeric: 807,
    exponent: 2,
    name: "Denar",
    symbol: None,
});
/// Kyat (MMK).
pub const MMK: Currency = Currency::iso_row(&IsoRow {
    code: "MMK",
    numeric: 104,
    exponent: 2,
    name: "Kyat",
    symbol: None,
});
/// Tugrik (MNT).
pub const MNT: Currency = Currency::iso_row(&IsoRow {
    code: "MNT",
    numeric: 496,
    exponent: 2,
    name: "Tugrik",
    symbol: None,
});
/// Pataca (MOP).
pub const MOP: Currency = Currency::iso_row(&IsoRow {
    code: "MOP",
    numeric: 446,
    exponent: 2,
    name: "Pataca",
    symbol: None,
});
/// Ouguiya (MRU).
pub const MRU: Currency = Currency::iso_row(&IsoRow {
    code: "MRU",
    numeric: 929,
    exponent: 2,
    name: "Ouguiya",
    symbol: None,
});
/// Mauritius Rupee (MUR).
pub const MUR: Currency = Currency::iso_row(&IsoRow {
    code: "MUR",
    numeric: 480,
    exponent: 2,
    name: "Mauritius Rupee",
    symbol: None,
});
/// Rufiyaa (MVR).
pub const MVR: Currency = Currency::iso_row(&IsoRow {
    code: "MVR",
    numeric: 462,
    exponent: 2,
    name: "Rufiyaa",
    symbol: None,
});
/// Malawi Kwacha (MWK).
pub const MWK: Currency = Currency::iso_row(&IsoRow {
    code: "MWK",
    numeric: 454,
    exponent: 2,
    name: "Malawi Kwacha",
    symbol: None,
});
/// Mexican Peso (MXN).
pub const MXN: Currency = Currency::iso_row(&IsoRow {
    code: "MXN",
    numeric: 484,
    exponent: 2,
    name: "Mexican Peso",
    symbol: Some("MX$"),
});
/// Mexican Unidad de Inversion (UDI) (MXV).
pub const MXV: Currency = Currency::iso_row(&IsoRow {
    code: "MXV",
    numeric: 979,
    exponent: 2,
    name: "Mexican Unidad de Inversion (UDI)",
    symbol: None,
});
/// Malaysian Ringgit (MYR).
pub const MYR: Currency = Currency::iso_row(&IsoRow {
    code: "MYR",
    numeric: 458,
    exponent: 2,
    name: "Malaysian Ringgit",
    symbol: None,
});
/// Mozambique Metical (MZN).
pub const MZN: Currency = Currency::iso_row(&IsoRow {
    code: "MZN",
    numeric: 943,
    exponent: 2,
    name: "Mozambique Metical",
    symbol: None,
});
/// Namibia Dollar (NAD).
pub const NAD: Currency = Currency::iso_row(&IsoRow {
    code: "NAD",
    numeric: 516,
    exponent: 2,
    name: "Namibia Dollar",
    symbol: None,
});
/// Naira (NGN).
pub const NGN: Currency = Currency::iso_row(&IsoRow {
    code: "NGN",
    numeric: 566,
    exponent: 2,
    name: "Naira",
    symbol: None,
});
/// Cordoba Oro (NIO).
pub const NIO: Currency = Currency::iso_row(&IsoRow {
    code: "NIO",
    numeric: 558,
    exponent: 2,
    name: "Cordoba Oro",
    symbol: None,
});
/// Norwegian Krone (NOK).
pub const NOK: Currency = Currency::iso_row(&IsoRow {
    code: "NOK",
    numeric: 578,
    exponent: 2,
    name: "Norwegian Krone",
    symbol: None,
});
/// Nepalese Rupee (NPR).
pub const NPR: Currency = Currency::iso_row(&IsoRow {
    code: "NPR",
    numeric: 524,
    exponent: 2,
    name: "Nepalese Rupee",
    symbol: None,
});
/// New Zealand Dollar (NZD).
pub const NZD: Currency = Currency::iso_row(&IsoRow {
    code: "NZD",
    numeric: 554,
    exponent: 2,
    name: "New Zealand Dollar",
    symbol: Some("NZ$"),
});
/// Rial Omani (OMR).
pub const OMR: Currency = Currency::iso_row(&IsoRow {
    code: "OMR",
    numeric: 512,
    exponent: 3,
    name: "Rial Omani",
    symbol: None,
});
/// Balboa (PAB).
pub const PAB: Currency = Currency::iso_row(&IsoRow {
    code: "PAB",
    numeric: 590,
    exponent: 2,
    name: "Balboa",
    symbol: None,
});
/// Sol (PEN).
pub const PEN: Currency = Currency::iso_row(&IsoRow {
    code: "PEN",
    numeric: 604,
    exponent: 2,
    name: "Sol",
    symbol: None,
});
/// Kina (PGK).
pub const PGK: Currency = Currency::iso_row(&IsoRow {
    code: "PGK",
    numeric: 598,
    exponent: 2,
    name: "Kina",
    symbol: None,
});
/// Philippine Peso (PHP).
pub const PHP: Currency = Currency::iso_row(&IsoRow {
    code: "PHP",
    numeric: 608,
    exponent: 2,
    name: "Philippine Peso",
    symbol: Some("₱"),
});
/// Pakistan Rupee (PKR).
pub const PKR: Currency = Currency::iso_row(&IsoRow {
    code: "PKR",
    numeric: 586,
    exponent: 2,
    name: "Pakistan Rupee",
    symbol: None,
});
/// Zloty (PLN).
pub const PLN: Currency = Currency::iso_row(&IsoRow {
    code: "PLN",
    numeric: 985,
    exponent: 2,
    name: "Zloty",
    symbol: None,
});
/// Guarani (PYG).
pub const PYG: Currency = Currency::iso_row(&IsoRow {
    code: "PYG",
    numeric: 600,
    exponent: 0,
    name: "Guarani",
    symbol: None,
});
/// Qatari Rial (QAR).
pub const QAR: Currency = Currency::iso_row(&IsoRow {
    code: "QAR",
    numeric: 634,
    exponent: 2,
    name: "Qatari Rial",
    symbol: None,
});
/// Romanian Leu (RON).
pub const RON: Currency = Currency::iso_row(&IsoRow {
    code: "RON",
    numeric: 946,
    exponent: 2,
    name: "Romanian Leu",
    symbol: None,
});
/// Serbian Dinar (RSD).
pub const RSD: Currency = Currency::iso_row(&IsoRow {
    code: "RSD",
    numeric: 941,
    exponent: 2,
    name: "Serbian Dinar",
    symbol: None,
});
/// Russian Ruble (RUB).
pub const RUB: Currency = Currency::iso_row(&IsoRow {
    code: "RUB",
    numeric: 643,
    exponent: 2,
    name: "Russian Ruble",
    symbol: None,
});
/// Rwanda Franc (RWF).
pub const RWF: Currency = Currency::iso_row(&IsoRow {
    code: "RWF",
    numeric: 646,
    exponent: 0,
    name: "Rwanda Franc",
    symbol: None,
});
/// Saudi Riyal (SAR).
pub const SAR: Currency = Currency::iso_row(&IsoRow {
    code: "SAR",
    numeric: 682,
    exponent: 2,
    name: "Saudi Riyal",
    symbol: None,
});
/// Solomon Islands Dollar (SBD).
pub const SBD: Currency = Currency::iso_row(&IsoRow {
    code: "SBD",
    numeric: 90,
    exponent: 2,
    name: "Solomon Islands Dollar",
    symbol: None,
});
/// Seychelles Rupee (SCR).
pub const SCR: Currency = Currency::iso_row(&IsoRow {
    code: "SCR",
    numeric: 690,
    exponent: 2,
    name: "Seychelles Rupee",
    symbol: None,
});
/// Sudanese Pound (SDG).
pub const SDG: Currency = Currency::iso_row(&IsoRow {
    code: "SDG",
    numeric: 938,
    exponent: 2,
    name: "Sudanese Pound",
    symbol: None,
});
/// Swedish Krona (SEK).
pub const SEK: Currency = Currency::iso_row(&IsoRow {
    code: "SEK",
    numeric: 752,
    exponent: 2,
    name: "Swedish Krona",
    symbol: None,
});
/// Singapore Dollar (SGD).
pub const SGD: Currency = Currency::iso_row(&IsoRow {
    code: "SGD",
    numeric: 702,
    exponent: 2,
    name: "Singapore Dollar",
    symbol: None,
});
/// Saint Helena Pound (SHP).
pub const SHP: Currency = Currency::iso_row(&IsoRow {
    code: "SHP",
    numeric: 654,
    exponent: 2,
    name: "Saint Helena Pound",
    symbol: None,
});
/// Leone (SLE).
pub const SLE: Currency = Currency::iso_row(&IsoRow {
    code: "SLE",
    numeric: 925,
    exponent: 2,
    name: "Leone",
    symbol: None,
});
/// Somali Shilling (SOS).
pub const SOS: Currency = Currency::iso_row(&IsoRow {
    code: "SOS",
    numeric: 706,
    exponent: 2,
    name: "Somali Shilling",
    symbol: None,
});
/// Surinam Dollar (SRD).
pub const SRD: Currency = Currency::iso_row(&IsoRow {
    code: "SRD",
    numeric: 968,
    exponent: 2,
    name: "Surinam Dollar",
    symbol: None,
});
/// South Sudanese Pound (SSP).
pub const SSP: Currency = Currency::iso_row(&IsoRow {
    code: "SSP",
    numeric: 728,
    exponent: 2,
    name: "South Sudanese Pound",
    symbol: None,
});
/// Dobra (STN).
pub const STN: Currency = Currency::iso_row(&IsoRow {
    code: "STN",
    numeric: 930,
    exponent: 2,
    name: "Dobra",
    symbol: None,
});
/// El Salvador Colon (SVC).
pub const SVC: Currency = Currency::iso_row(&IsoRow {
    code: "SVC",
    numeric: 222,
    exponent: 2,
    name: "El Salvador Colon",
    symbol: None,
});
/// Syrian Pound (SYP).
pub const SYP: Currency = Currency::iso_row(&IsoRow {
    code: "SYP",
    numeric: 760,
    exponent: 2,
    name: "Syrian Pound",
    symbol: None,
});
/// Lilangeni (SZL).
pub const SZL: Currency = Currency::iso_row(&IsoRow {
    code: "SZL",
    numeric: 748,
    exponent: 2,
    name: "Lilangeni",
    symbol: None,
});
/// Baht (THB).
pub const THB: Currency = Currency::iso_row(&IsoRow {
    code: "THB",
    numeric: 764,
    exponent: 2,
    name: "Baht",
    symbol: None,
});
/// Somoni (TJS).
pub const TJS: Currency = Currency::iso_row(&IsoRow {
    code: "TJS",
    numeric: 972,
    exponent: 2,
    name: "Somoni",
    symbol: None,
});
/// Turkmenistan New Manat (TMT).
pub const TMT: Currency = Currency::iso_row(&IsoRow {
    code: "TMT",
    numeric: 934,
    exponent: 2,
    name: "Turkmenistan New Manat",
    symbol: None,
});
/// Tunisian Dinar (TND).
pub const TND: Currency = Currency::iso_row(&IsoRow {
    code: "TND",
    numeric: 788,
    exponent: 3,
    name: "Tunisian Dinar",
    symbol: None,
});
/// Pa’anga (TOP).
pub const TOP: Currency = Currency::iso_row(&IsoRow {
    code: "TOP",
    numeric: 776,
    exponent: 2,
    name: "Pa’anga",
    symbol: None,
});
/// Turkish Lira (TRY).
pub const TRY: Currency = Currency::iso_row(&IsoRow {
    code: "TRY",
    numeric: 949,
    exponent: 2,
    name: "Turkish Lira",
    symbol: None,
});
/// Trinidad and Tobago Dollar (TTD).
pub const TTD: Currency = Currency::iso_row(&IsoRow {
    code: "TTD",
    numeric: 780,
    exponent: 2,
    name: "Trinidad and Tobago Dollar",
    symbol: None,
});
/// New Taiwan Dollar (TWD).
pub const TWD: Currency = Currency::iso_row(&IsoRow {
    code: "TWD",
    numeric: 901,
    exponent: 2,
    name: "New Taiwan Dollar",
    symbol: Some("NT$"),
});
/// Tanzanian Shilling (TZS).
pub const TZS: Currency = Currency::iso_row(&IsoRow {
    code: "TZS",
    numeric: 834,
    exponent: 2,
    name: "Tanzanian Shilling",
    symbol: None,
});
/// Hryvnia (UAH).
pub const UAH: Currency = Currency::iso_row(&IsoRow {
    code: "UAH",
    numeric: 980,
    exponent: 2,
    name: "Hryvnia",
    symbol: None,
});
/// Uganda Shilling (UGX).
pub const UGX: Currency = Currency::iso_row(&IsoRow {
    code: "UGX",
    numeric: 800,
    exponent: 0,
    name: "Uganda Shilling",
    symbol: None,
});
/// US Dollar (USD).
pub const USD: Currency = Currency::iso_row(&IsoRow {
    code: "USD",
    numeric: 840,
    exponent: 2,
    name: "US Dollar",
    symbol: Some("$"),
});
/// US Dollar (Next day) (USN).
pub const USN: Currency = Currency::iso_row(&IsoRow {
    code: "USN",
    numeric: 997,
    exponent: 2,
    name: "US Dollar (Next day)",
    symbol: None,
});
/// Uruguay Peso en Unidades Indexadas (UI) (UYI).
pub const UYI: Currency = Currency::iso_row(&IsoRow {
    code: "UYI",
    numeric: 940,
    exponent: 0,
    name: "Uruguay Peso en Unidades Indexadas (UI)",
    symbol: None,
});
/// Peso Uruguayo (UYU).
pub const UYU: Currency = Currency::iso_row(&IsoRow {
    code: "UYU",
    numeric: 858,
    exponent: 2,
    name: "Peso Uruguayo",
    symbol: None,
});
/// Unidad Previsional (UYW).
pub const UYW: Currency = Currency::iso_row(&IsoRow {
    code: "UYW",
    numeric: 927,
    exponent: 4,
    name: "Unidad Previsional",
    symbol: None,
});
/// Uzbekistan Sum (UZS).
pub const UZS: Currency = Currency::iso_row(&IsoRow {
    code: "UZS",
    numeric: 860,
    exponent: 2,
    name: "Uzbekistan Sum",
    symbol: None,
});
/// Bolívar Soberano (VED).
pub const VED: Currency = Currency::iso_row(&IsoRow {
    code: "VED",
    numeric: 926,
    exponent: 2,
    name: "Bolívar Soberano",
    symbol: None,
});
/// Bolívar Soberano (VES).
pub const VES: Currency = Currency::iso_row(&IsoRow {
    code: "VES",
    numeric: 928,
    exponent: 2,
    name: "Bolívar Soberano",
    symbol: None,
});
/// Dong (VND).
pub const VND: Currency = Currency::iso_row(&IsoRow {
    code: "VND",
    numeric: 704,
    exponent: 0,
    name: "Dong",
    symbol: Some("₫"),
});
/// Vatu (VUV).
pub const VUV: Currency = Currency::iso_row(&IsoRow {
    code: "VUV",
    numeric: 548,
    exponent: 0,
    name: "Vatu",
    symbol: None,
});
/// Tala (WST).
pub const WST: Currency = Currency::iso_row(&IsoRow {
    code: "WST",
    numeric: 882,
    exponent: 2,
    name: "Tala",
    symbol: None,
});
/// Arab Accounting Dinar (XAD).
pub const XAD: Currency = Currency::iso_row(&IsoRow {
    code: "XAD",
    numeric: 396,
    exponent: 2,
    name: "Arab Accounting Dinar",
    symbol: None,
});
/// CFA Franc BEAC (XAF).
pub const XAF: Currency = Currency::iso_row(&IsoRow {
    code: "XAF",
    numeric: 950,
    exponent: 0,
    name: "CFA Franc BEAC",
    symbol: Some("FCFA"),
});
/// East Caribbean Dollar (XCD).
pub const XCD: Currency = Currency::iso_row(&IsoRow {
    code: "XCD",
    numeric: 951,
    exponent: 2,
    name: "East Caribbean Dollar",
    symbol: Some("EC$"),
});
/// Caribbean Guilder (XCG).
pub const XCG: Currency = Currency::iso_row(&IsoRow {
    code: "XCG",
    numeric: 532,
    exponent: 2,
    name: "Caribbean Guilder",
    symbol: Some("Cg."),
});
/// CFA Franc BCEAO (XOF).
pub const XOF: Currency = Currency::iso_row(&IsoRow {
    code: "XOF",
    numeric: 952,
    exponent: 0,
    name: "CFA Franc BCEAO",
    symbol: Some("F CFA"),
});
/// CFP Franc (XPF).
pub const XPF: Currency = Currency::iso_row(&IsoRow {
    code: "XPF",
    numeric: 953,
    exponent: 0,
    name: "CFP Franc",
    symbol: Some("CFPF"),
});
/// Yemeni Rial (YER).
pub const YER: Currency = Currency::iso_row(&IsoRow {
    code: "YER",
    numeric: 886,
    exponent: 2,
    name: "Yemeni Rial",
    symbol: None,
});
/// Rand (ZAR).
pub const ZAR: Currency = Currency::iso_row(&IsoRow {
    code: "ZAR",
    numeric: 710,
    exponent: 2,
    name: "Rand",
    symbol: None,
});
/// Zambian Kwacha (ZMW).
pub const ZMW: Currency = Currency::iso_row(&IsoRow {
    code: "ZMW",
    numeric: 967,
    exponent: 2,
    name: "Zambian Kwacha",
    symbol: None,
});
/// Zimbabwe Gold (ZWG).
pub const ZWG: Currency = Currency::iso_row(&IsoRow {
    code: "ZWG",
    numeric: 924,
    exponent: 2,
    name: "Zimbabwe Gold",
    symbol: None,
});

/// Every bundled ISO currency, sorted by code.
pub(crate) static TABLE: [Currency; 165] = [
    AED, AFN, ALL, AMD, AOA, ARS, AUD, AWG, AZN, BAM, BBD, BDT, BHD, BIF, BMD, BND, BOB, BOV, BRL, BSD, BTN, BWP, BYN,
    BZD, CAD, CDF, CHE, CHF, CHW, CLF, CLP, CNY, COP, COU, CRC, CUP, CVE, CZK, DJF, DKK, DOP, DZD, EGP, ERN, ETB, EUR,
    FJD, FKP, GBP, GEL, GHS, GIP, GMD, GNF, GTQ, GYD, HKD, HNL, HTG, HUF, IDR, ILS, INR, IQD, IRR, ISK, JMD, JOD, JPY,
    KES, KGS, KHR, KMF, KPW, KRW, KWD, KYD, KZT, LAK, LBP, LKR, LRD, LSL, LYD, MAD, MDL, MGA, MKD, MMK, MNT, MOP, MRU,
    MUR, MVR, MWK, MXN, MXV, MYR, MZN, NAD, NGN, NIO, NOK, NPR, NZD, OMR, PAB, PEN, PGK, PHP, PKR, PLN, PYG, QAR, RON,
    RSD, RUB, RWF, SAR, SBD, SCR, SDG, SEK, SGD, SHP, SLE, SOS, SRD, SSP, STN, SVC, SYP, SZL, THB, TJS, TMT, TND, TOP,
    TRY, TTD, TWD, TZS, UAH, UGX, USD, USN, UYI, UYU, UYW, UZS, VED, VES, VND, VUV, WST, XAD, XAF, XCD, XCG, XOF, XPF,
    YER, ZAR, ZMW, ZWG,
];
