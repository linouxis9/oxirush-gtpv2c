#!/usr/bin/env python3
"""Draft the registry of the crate from the fixtures of TS 29.274 (tests/spec/*.tsv, with
errata.tsv): the IE types (src/ie_types.rs, one line each), the tables of clause 7
(src/registry_tables.rs, one row each), the message types (src/message_types.rs), and a layout of the octets of
each IE type that has no type of its own in src (src/values_octets.rs). The draft is
reviewed and formatted with `cargo fmt`, and the test `spec` compares the crate with the
fixtures.

    python3 tests/spec/draft.py .
"""
import glob
import re
import sys
import textwrap
from collections import OrderedDict

crate = sys.argv[1]
spec = f'{crate}/tests/spec'


def tsv(name):
    return [line.rstrip('\n').split('\t') for line in open(f'{spec}/{name}', encoding='utf-8') if not line.startswith('#')]


def pascal(text):
    words = re.findall(r'[A-Za-z0-9]+', text)
    out = ''.join(w[:1].upper() + w[1:].lower() for w in words)
    return re.sub(r'^(\d)', r'N\1', out)


KEYWORDS = {'type', 'ref', 'match', 'self', 'mod', 'use', 'in', 'as', 'fn', 'move', 'extra', 'order'}


def snake(text):
    words = re.findall(r'[A-Za-z0-9]+', text.replace('(e)', 'e').replace("'s ", ' '))
    out = '_'.join(w.lower() for w in words)
    out = re.sub(r'^(\d)', r'n\1', out)
    return out + '_' if out in KEYWORDS else out


def wrapped(text):
    """The lines of a documentation comment."""
    return ['    /// ' + line for line in textwrap.wrap(text, 88, break_on_hyphens=False)]


def norm(text):
    return re.sub(r'[^a-z0-9]', '', text.lower())


errata = {(kind, table): read for kind, table, _, read, _ in tsv('errata.tsv') if kind in ('number', 'grouped')}
names = {written: read for kind, _, written, read, _ in tsv('errata.tsv') if kind == 'ie-name'}
renames = {(table, written): read for kind, table, written, read, _ in tsv('errata.tsv') if kind == 'rename'}
repeats = {written: read for kind, _, written, read, _ in tsv('errata.tsv') if kind == 'repeat'}
aliases = {written: int(read) for kind, _, written, read, _ in tsv('errata.tsv') if kind == 'ie-type'}
expanded = {written: [int(t) for t in read.split()] for kind, _, written, read, _ in tsv('errata.tsv') if kind == 'expand'}

# The IE types of Table 8.1-1
types = OrderedDict()
for number, name, reference, fixed in tsv('ie-types.tsv'):
    if not number.isdigit() or name.startswith(('Reserved', 'Spare')):
        continue
    name = names.get(name, name)
    found = re.match(r'(Fixed Length|Variable Length|Variable|Extendable)\s*/\s*(\S+)', reference)
    other = re.search(r'TS (\d+\.\d+)', reference)
    if found:
        form, clause = {'Fixed Length': 'fixed', 'Variable Length': 'variable', 'Variable': 'variable', 'Extendable': 'extendable'}[found.group(1)], found.group(2)
    elif other:
        form, clause = 'variable', 'TS ' + other.group(1)
    else:
        continue
    # The smallest of "9/21/25"
    fixed = fixed.strip().split('/')[0] if re.fullmatch(r'\d+(/\d+)*', fixed.strip()) else ''
    short = re.search(r'\(([^)]*)\)\s*$', name)
    short = short.group(1) if short else None
    # An abbreviation in capitals names the type (IMSI, F-TEID); another the name without it
    acronym = short and re.fullmatch(r'[A-Z0-9][A-Z0-9a-z/-]*', short) and sum(c.isupper() for c in short) >= 2
    rust = pascal(short) if acronym else pascal(re.sub(r'\s*\([^)]*\)\s*$', '', name))
    if name.startswith('MM Context'):
        # Six types of one name: MmContextEpsSecurityContextAndQuadruplets
        rust = pascal(name)
    types[int(number)] = dict(name=name, form=form, clause=clause, fixed=fixed, rust=rust, short=short)

# The types that src defines by hand: a struct, an enum, or a line of a macro
WRITTEN = {'ie_types.rs', 'registry_tables.rs', 'message_types.rs', 'values_octets.rs'}
sources = [open(path, encoding='utf-8').read() for path in sorted(glob.glob(f'{crate}/src/*.rs'))
           if path.rsplit('/')[-1] not in WRITTEN]
DEFINED = re.compile(r'^ *(?:pub (?:struct|enum) (\w+)|(\w+)(?:\(\w+\))? "[^"]+" ")', re.M)
defined = {name for source in sources for found in DEFINED.findall(source) for name in found}
laid_out = {number for number, info in types.items() if info['rust'] in defined}

# What the tables name an IE type by
by_name = {}
for number, info in types.items():
    by_name.setdefault(norm(info['name']), number)
    if info['short']:
        by_name.setdefault(norm(info['short']), number)
    by_name.setdefault(norm(re.sub(r'\s*\([^)]*\)\s*$', '', info['name'])), number)
for alias, number in aliases.items():
    by_name.setdefault(norm(alias), number)


def type_of(cell):
    cell = re.sub(r'\s*\((?:See )?NOTE[^)]*\)', '', cell).strip()
    for key in (norm(cell), norm(re.sub(r'\s*\([^)]*\)\s*$', '', cell))):
        if key in by_name:
            return by_name[key]
    sys.exit(f'no IE type of the name {cell!r}')


# The field of each MM Context type of an expanded row
MM_SUFFIX = {103: 'gsm_triplets', 104: 'umts_cipher_quintuplets', 105: 'gsm_cipher_quintuplets',
             106: 'umts_quintuplets', 107: 'eps', 108: 'umts_quadruplets_quintuplets'}

def presence_of(ps):
    presence = 'M' if all(p == 'M' for p in ps) else max((p for p in ps if p != 'M'), key=PRESENCE_RANK.get, default='C')
    return 'C' if 'M' in ps and presence != 'M' else presence


PRESENCE_RANK = {'M': 0, 'C': 1, 'CO': 2, 'O': 3}

# The tables of clause 7, a row of several lines (the presences of other interfaces) once,
# of its weakest presence where the lines differ, and mandatory where each line is
tables = OrderedDict()
for line in tsv('tables.tsv'):
    if line[0] == 'table':
        _, number, caption, prelude = line[:4]
        prelude = errata.get(('grouped', number), prelude)
        number = errata.get(('number', number), number)
        tables[number] = dict(caption=caption, prelude=prelude, rows=[], number=number)
        current = tables[number]
    elif line[0] in ('row', 'also'):
        _, _, name, presence, ie_type, instance, several = line
        several = repeats.get(f'{name} {several}', several)
        repeat = {'once': '', 'several': '*'}.get(several, several.replace('up to ', '*'))
        # A note of a name is no part of it: "Additional Protocol Configuration Options (APCO) (NOTE 29)"
        name = re.sub(r'\s*\((?:See )?NOTE[^)]*\)', '', name).strip()
        rows = current['rows']
        if instance == 'VS':
            continue
        if ie_type in expanded:
            for t in expanded[ie_type]:
                kind = re.search(r'\(([^)]*)\)', types[t]['name']).group(1)
                rows.append(dict(name=f'{name} ({kind})', presences=['C'], type=t, instance=instance, several=repeat,
                                 field=snake(name) + '_' + MM_SUFFIX[t]))
            continue
        t = type_of(ie_type)
        last = rows[-1] if rows else None
        # A line of a merged row may leave its instance empty: the row's
        if not instance and last and last['name'] == name:
            instance = last['instance']
        if not instance.isdigit():
            sys.exit(f'no instance of {name} in Table {current["number"]}')
        # A row of the name of another of the table, by errata.tsv
        name = renames.get((current['number'], f'{name} {instance}'), name)
        if last and (last['name'], last['type'], last['instance']) == (name, t, instance):
            last['presences'].append(presence)
            last['several'] = last['several'] or repeat
            continue
        rows.append(dict(name=name, presences=[presence], type=t, instance=instance, several=repeat))
# Rows of one type and instance, which the wire does not tell apart: one row of their
# roles, named by the type (errata.tsv, `shared`)
for table in tables.values():
    merged = []
    for row in table['rows']:
        same = next((m for m in merged if (m['type'], m['instance']) == (row['type'], row['instance'])), None)
        if same is None:
            merged.append(row)
            continue
        if 'roles' not in same:
            same['roles'] = [dict(same)]
        same['roles'].append(row)
    for row in merged:
        if 'roles' in row:
            row['name'] = re.sub(r'\s*\([^)]*\)\s*$', '', types[row['type']]['name'])
            row['field'] = snake(row['name'])
    table['rows'] = merged
for table in tables.values():
    for row in table['rows']:
        ps = row['presences']
        row['presence'] = presence_of(ps)
        for role in row.get('roles', []):
            role['presence'] = presence_of(role['presences'])

order = list(tables)
grouped_types = {int(t['prelude']) for t in tables.values() if t['prelude'].isdigit()}

message_numbers = {}
for number, name, *_ in tsv('message-types.tsv'):
    message_numbers[norm(re.sub(r'\s*\(.*$', '', name))] = int(number)


def message_of(table):
    caption = re.sub(r'^Information Elements? in (an? )?', '', table['caption'])
    # "Configuration Transfer Tunnel Message", which Table 6.1-1 has without the last word
    if norm(caption) not in message_numbers:
        caption = caption.removesuffix(' Message')
    return caption, message_numbers.get(norm(caption))


def named(caption):
    """The name of a message or a grouped IE from the caption of its table."""
    caption = re.sub(r'^Information Elements? in (an? |the )?', '', caption)
    return caption if norm(caption) in message_numbers else caption.removesuffix(' Message')


def words(text):
    return set(re.findall(r'[a-z0-9]+', text.lower().replace('contexts', 'context'))) - {
        'within', 'the', 'a', 'an', 'in', 'of', 'ie', 'information', 'elements', 'element', 'with'}


def child_table(parent, row):
    """The table of the content of a grouped row of `parent`: a table of its IE type after
    the parent's and before the next message's, whose caption is nearest the row's name."""
    candidates = []
    for number in order[order.index(parent) + 1:]:
        table = tables[number]
        if not table['prelude'].isdigit():
            if message_of(table)[1] is not None:
                break
            continue
        if int(table['prelude']) == row['type']:
            candidates.append(number)
    if not candidates:
        # One of its clause, or another's of the same type (Overload Control Information)
        clause = parent.split('-')[0] + '-'
        same = [n for n in order if tables[n]['prelude'] == str(row['type'])]
        candidates = [n for n in same if n.startswith(clause)] or same
    if not candidates:
        return None
    return max(candidates, key=lambda n: (len(words(tables[n]['caption']) & words(row['name'])), -order.index(n)))


rust_names, used = {}, {t['rust'] for t in types.values()}
for number in order:
    table = tables[number]
    caption = re.sub(r'\s+with(in)?\s+', ' in ', message_of(table)[0])
    base = pascal(caption)
    name = base
    if name in used:
        name = base + 'T' + re.sub(r'\W', '_', number)
    used.add(name)
    rust_names[number] = name

# The tables of one content have one type, which errata.tsv names: of the first of them
shares, summaries = {}, {}
for kind, first, others, name, summary in tsv('errata.tsv'):
    if kind != 'type':
        continue
    rust_names[first], summaries[first] = name, summary
    for number in others.split():
        same = [[(row['name'], row['type'], row['instance'], row['presence'], row['several']) for row in tables[n]['rows']]
                for n in (first, number)]
        if same[0] != same[1]:
            sys.exit(f'Tables {first} and {number} have other rows')
        rust_names[number] = name
        shares[number] = first
assert len(set(rust_names.values())) == len(order) - len(shares)

conditions = [line for line in tsv('conditions.tsv')]

# The types that borrow from the octets of the message: a struct with a lifetime, and a line
# `Type "Name" "clause"` of the macros that write such structs
borrows = {info['rust'] for number, info in types.items() if number not in laid_out} | set(rust_names.values())
for source in glob.glob(f'{crate}/src/*.rs'):
    text = open(source, encoding='utf-8').read()
    borrows |= set(re.findall(r"^ *pub struct (\w+)<'a>", text, re.M))
    borrows |= set(re.findall(r'^ *(\w+) "[^"]+" "', text, re.M))


def lifetime(rust):
    return rust + "<'a>" if rust in borrows else rust


placed = {}
messages = []
blocks = []
for number in order:
    table = tables[number]
    if table['prelude'].isdigit():
        code = int(table['prelude'])
        head = f'    group {rust_names[number]} = {code}, "{types[code]["name"]}", "Table {number}" {{'
    else:
        message, code = message_of(table)
        if code is None:
            sys.exit(f'no message type of Table {number}: {table["caption"]}')
        messages.append((code, rust_names[number]))
        head = f'    message {rust_names[number]} = {code}, "{message}", "Table {number}" {{'
    lines = ['gtpv2c_table! {', f'    /// {named(table["caption"])} (TS 29.274, Table {number}).', head]
    if number == '7.3.1-1':
        lines[1] += ' `new()` does not take the MM'
        lines.insert(2, '    /// Context: add the one of its type, which the message needs.')
    also = [n for n in order if shares.get(n) == number]
    if also:
        lines[1:2] = [f'    /// {summaries[number]} (TS 29.274, Table {number}).', '    ///',
                      *wrapped(f'Tables {", ".join(also)} have the same rows.')]
    fields = set()
    for row in table['rows']:
        field = row.get('field') or snake(re.sub(r'\s*\([^)]*\)', '', row['name']))
        # Create Session uses IE 87, instance 1 for the PGW in both directions.
        if number in ('7.2.1-1', '7.2.2-1') and (row['type'], row['instance']) == (87, '1'):
            field = 'pgw_control_plane_f_teid'
        if field in fields:
            field = f'{field}_{row["instance"]}'
        while field in fields:
            field += '_'
        fields.add(field)
        if row['type'] in grouped_types:
            child = child_table(number, row)
            if child is None:
                sys.exit(f'no table of the content of {row["name"]} in Table {number}')
            placed.setdefault(child, number)
            ty = rust_names[child]
        else:
            ty = types[row['type']]['rust']
        repeat = row['several']
        roles = ''
        if 'roles' in row:
            # The field holds the IEs of each of its roles
            if not any(role['several'] for role in row['roles']):
                repeat = f'*{len(row["roles"])}'
            roles = ' roles [' + ', '.join(f'"{role["name"]}" {role["presence"]}{role["several"]} []' for role in row['roles']) + ']'
        name = row['name'].replace('"', '\\"')
        condition = ''
        for table_of, row_name, kind, expression, _ in conditions:
            # The first line of the row, one condition for each
            if table_of in ('*', number) and row_name == row['name'] and not condition:
                expression = expression.replace('{field}', field)
                condition = f' if |s| {expression}' if kind == 'if' else f' absent(|s| {expression})'
        lines.append(f'        {field}: "{name}" {row["presence"]}{repeat} {lifetime(ty)} {row["instance"]} []{roles}{condition},')
    lines += ['    }', '}', '']
    if number not in shares:
        blocks.append('\n'.join(lines))

# A message of the header alone, of errata.tsv: a table of no rows
for kind, clause, _, code, _ in tsv('errata.tsv'):
    if kind == 'message':
        name = next(n for c, n, *_ in tsv('message-types.tsv') if c == code)
        name = re.sub(r'\s*\(.*$', '', name)
        rust = pascal(name)
        messages.append((int(code), rust))
        blocks.append('\n'.join(['gtpv2c_table! {', f'    /// {name} (§{clause}). It has no IE.',
                                  f'    message {rust} = {code}, "{name}", "{clause}" {{', '    }', '}', '']))

unplaced = [n for n in order if tables[n]['prelude'].isdigit() and n not in placed]
for number in unplaced:
    print('a table of no row:', number, tables[number]['caption'], file=sys.stderr)

contents = OrderedDict()
for number in order:
    if tables[number]['prelude'].isdigit():
        if number not in shares:
            contents.setdefault(int(tables[number]['prelude']), []).append(lifetime(rust_names[number]))

out = ['gtpv2c_ies! {']
for number, info in types.items():
    if number in grouped_types:
        out.append(f'    {number} "{info["name"]}" grouped "{info["clause"]}" => {", ".join(contents[number])};')
    else:
        fixed = f'({info["fixed"]})' if info['fixed'] else ''
        out.append(f'    {number} "{info["name"]}" {info["form"]}{fixed} "{info["clause"]}" => {lifetime(info["rust"])};')
open(f'{crate}/src/ie_types.rs', 'w').write('\n'.join([*out, '}']) + '\n')
open(f'{crate}/src/registry_tables.rs', 'w').write('\n'.join(blocks) + '\n')
kinds = [(int(n), name, first.strip() == 'X', then.strip() == 'X')
         for n, name, first, then, *_ in tsv('message-types.tsv') if n.isdigit()]
initial = sorted(n for n, _, first, _ in kinds if first)
only_triggered = {n for n, _, first, then in kinds if then and not first}
# §4.2.5: the reply to an initial message has the next number, and a Context Response is the
# one triggered message with a reply
replied = sorted([n for n in initial if n + 1 in only_triggered] + [131])
assert {131, 132} <= only_triggered
listed = []
for signature, matching, doc in [
    ('pub fn is_initial', initial, 'Returns whether the type is an initial message (Table 6.1-1).'),
    ('pub(crate) fn has_reply', replied,
     'Whether a message of this type has a reply, whose type is the next number (§4.2.5).'),
    ('#[cfg(feature = "node")]\npub(crate) fn is_command', sorted(n for n, name, *_ in kinds if 'Command' in name),
     'Whether the type is a command, whose sequence number has its first bit set (§7.6).'),
    ('#[cfg(feature = "node")]\npub(crate) fn follows_command', sorted(n for n, _, first, then in kinds if first and then),
     'Whether a request of this type can be the reply to a command (§4.2.5).'),
]:
    listed += [f'/// {doc}', f'{signature}(message_type: u8) -> bool {{',
               '    matches!(message_type, ' + ' | '.join(map(str, matching)) + ')', '}', '']
with_cause = []
for number in order:
    table = tables[number]
    if table['prelude'].isdigit() or message_of(table)[1] is None:
        continue
    for row in table['rows']:
        if row['type'] == 2 and row['instance'] == '0' and not row['several']:
            with_cause.append((rust_names[number], snake(re.sub(r'\s*\([^)]*\)', '', row['name']))))
listed += ["impl Body<'_> {", '    /// Returns the Cause of the message, if it has one.',
           '    pub fn cause(&self) -> Option<CauseValue> {', '        let cause = match self {']
listed += [f'            Self::{ty}(body) => &body.{field},' for ty, field in with_cause]
listed += ['            _ => return None,', '        };', '        cause.as_ref().map(|cause| cause.value)', '    }', '}', '']
with_recovery = []
for number in order:
    table = tables[number]
    if table['prelude'].isdigit() or message_of(table)[1] is None:
        continue
    for row in table['rows']:
        if row['type'] == 3 and row['instance'] == '0' and not row['several']:
            with_recovery.append((rust_names[number], snake(re.sub(r'\s*\([^)]*\)', '', row['name']))))
listed += ["impl Body<'_> {", '    /// Returns the Restart Counter of the message, if it has a Recovery.',
           '    pub fn recovery(&self) -> Option<u8> {', '        let recovery = match self {']
listed += [f'            Self::{ty}(body) => &body.{field},' for ty, field in with_recovery]
listed += ['            _ => return None,', '        };', '        recovery.as_ref().map(|recovery| recovery.value)', '    }', '}', '']
# The F-TEID of the sender, which says whose counter a Recovery has (TS 23.007 §18)
listed += ['#[cfg(feature = "node")]', "impl Body<'_> {",
           '    /// The F-TEID that the sender gives for itself, in a message that can have a Recovery.',
           '    pub(crate) fn sender(&self) -> Option<&crate::FTeid> {', '        match self {']
for number in order:
    if rust_names[number] in dict(with_recovery):
        for row in tables[number]['rows']:
            if row['type'] == 87 and row['name'].startswith('Sender') and row['instance'] == '0':
                listed.append(f'            Self::{rust_names[number]}(body) => body.{snake(row["name"])}.as_ref(),')
listed += ['            _ => None,', '        }', '    }', '}', '']
codes = {rust_names[n]: message_of(tables[n])[1] for n in order if not tables[n]['prelude'].isdigit() and message_of(tables[n])[1] is not None}
# Those of a response or another triggered message: an initial message is answered
listed += ['rejections! {']
for ty, field in with_cause:
    if codes.get(ty) in initial:
        continue
    assert field == 'cause'
    if ty == 'UeRegistrationQueryResponse':
        listed.append('    /// Add the IMSI of the request (§6.1.1).')
    listed.append(f'    {codes[ty]} {ty};')
listed += ['}', '']
listed += ['gtpv2c_messages! {'] + [f'    {code} {name} [],' for code, name in sorted(messages)] + ['}']
open(f'{crate}/src/message_types.rs', 'w').write('\n'.join(listed) + '\n')

vals = ['crate::macros::gtpv2c_octets! {']
for number, info in types.items():
    if number in grouped_types or number in laid_out:
        continue
    clause = info["clause"] if info["clause"].startswith("TS") else f'§{info["clause"]}'
    # No table has a row for a Private Extension
    kept = ' A message keeps it in `raw`.' if number == 255 else ''
    vals.append(f'    /// {info["name"]} ({clause}), as octets.{kept}')
    # `Debug` does not print these octets: the PCO, the APCO, the ePCO and a Complete Request
    # Message can hold a password, an MM Context and an F-Container hold keys, and nobody
    # knows what a Private Extension holds
    secret = ', secret' if number in {78, *range(103, 109), 116, 118, 163, 197, 255} else ''
    vals.append(f'    {info["rust"].removesuffix("<\'a>")} "{info["name"]}" "{info["clause"]}"{secret};')
vals.append('}')
open(f'{crate}/src/values_octets.rs', 'w').write('\n'.join(vals) + '\n')
print(f'{len(types)} IE types, {len(tables)} tables, {sum(len(t["rows"]) for t in tables.values())} rows, {len(messages)} messages', file=sys.stderr)
