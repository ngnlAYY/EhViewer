# ehviewer-i18n

The application's string catalog: every user-visible string and plural of the
application, in every locale it ships, as typed keys. The crate depends on no
UI toolkit; a renderer holds one `Catalog` and maps the typed view data of the
screens to keys.

## Resources

`resources/<directory>/strings.xml` and `plurals.xml` are the Android
resource files of the application: `base` (English, the unqualified resources),
`de`, `es`, `fr`, `ja`, `ko`, `nb-rNO`, `th`, `tr`, `zh-rCN`, `zh-rHK` and
`zh-rTW`. They are the only source: `build.rs` reads them and generates

- `Str`, one variant per `<string>` of the base (562), and `Plural`, one per
  `<plurals>` (8), named from the resource name (`error_509` is
  `Str::Error509`); `name()` gives the resource name, `Str::is_translatable`
  is false for `translatable="false"` (they exist only in the base) and
  `Str::arguments` lists the argument kinds of the template;
- the compiled text of every resource of every locale.

The build fails when a resource breaks a rule: an unescaped apostrophe, a bad
`\u` escape, a nested `xliff:g`, a string the base does not define, a
translatable string with several arguments that are not all positional, a
locale whose arguments differ from the base's, a plural without `other` or
with an argument other than the count.

## Values

A value is what Android's resource compiler (aapt2, `ResourceParser` and
`ResourceUtils::StringBuilder`) gives the application: plain text and spans.

| Rule | Shipped strings |
| --- | --- |
| Entities resolve before compiling (`&gt;`, `&lt;`, `&amp;`, `&#8230;`); escaped markup stays text | used |
| Outside double quotes, runs of ASCII whitespace become one space | used |
| Without a span, the first text loses leading and the last trailing whitespace | used |
| `\'`, `\"`, `\n`, `\uXXXX`, `\?` | used |
| A bare `"` toggles quoting and disappears | used (`filter_tip` in `es`) |
| Inline `<b>`, `<i>`, `<u>`, `<strike>` become spans in UTF-16 units | used (`format_*`) |
| `\t`, `\\`, `\@`, `\#`, any other escaped character, quoted whitespace, `xliff:g`, span attributes | not used |

An unescaped apostrophe outside quotes is an error. `Catalog::text` is the plain
text and `Catalog::spans` the spans. A text ending in a lone `%` (`5%`) is plain
text without arguments.

## Formatting

`Catalog::format(key, &[Arg])` renders the template as `String.format` does:
`%s` (text or integer), `%d`, `%f` (default six decimals, rounded half up from
the shortest digits of the value, the decimal separator of the locale's
language), positions `%1$s`, width, `-` and `0` flags, precision of `%s` and
`%f`, `%%` and `%n`. Every conversion of the shipped strings (`%s`, `%d`,
`%1$s`, `%2$s`, `%1$d`, `%2$d`, `%2$.2f`, `%3$d`, `%%`) is inside the subset;
anything else is a build error. A missing or mistyped argument is a
`FormatError`, never a panic.

`Catalog::one_decimal(value)` is a number with one decimal after the same
separator, for the sizes and speeds that are built outside a template.
`Catalog::byte_count(bytes)` is a size in binary units (`B`, `KiB`, `MiB`,
`GiB`), with that one decimal above bytes.

## Plurals

`Catalog::plural(key, count, &[Arg])` picks the item of the CLDR cardinal
category of the count for the locale's language: `one` for 1 in `en`, `de`, `nb`
and `tr`; `one` for 0 and 1 in `fr`; `one` for 1 in `es`; `many` for multiples of
a million in `fr` and `es`; only `other` in `ja`, `ko`, `th` and `zh`. A category
without item uses `other`. A plural the locale lacks (`de`, `tr`) comes from the
base with the locale's rule.

## Locales

`Locale` is a resource directory. `Locale::resolve(&tags)` takes an ordered
list of BCP 47 tags and returns the first locale that serves one:

- the language decides (`en` is the base, `nb` and `no` are `nb-rNO`); region,
  variants and extensions do not matter;
- Chinese goes by script, else by region: `Hant` or `TW`, `HK`, `MO` is
  traditional (`HK` and `MO` select `zh-rHK`, the rest `zh-rTW`); every other
  Chinese tag (`zh`, `CN`, `SG`, `Hans`) selects `zh-rCN`;
- no tag served: the base.

`Locale::for_setting(setting, device_tags)` applies the language setting of
`ehviewer_domain::settings::language`: a tag selects its locale, `system`
follows the device list. A string a locale lacks comes from the next locale of
`Locale::chain`: `zh-rHK` and `zh-rTW` fill in for each other (they match the
same requests), then the base.

## Use

```rust
use ehviewer_i18n::{Arg, Catalog, Plural, Str};

let catalog = Catalog::for_tags(&["de-DE"]);
let title = catalog.text(Str::Settings);
let rating = catalog.format(Str::RatingText, &[Arg::Text("GREAT"), Arg::Float(4.5), Arg::Int(12)]);
let pages = catalog.plural(Plural::PageCount, 3, &[Arg::Int(3)]);
```

A catalog holds only its locale; it is `Copy`.

## Tests

The tests parse every locale, count the keys of each, check the escapes,
quotes, whitespace, entities and markup on real entries, format every string of
every locale with sample arguments, check each plural rule and the locale
resolution cases.
