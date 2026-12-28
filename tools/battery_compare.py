"""Two batteries' summaries side by side, the changes worth a look flagged (tools/mac_battery.sh's or
tools/quest_battery.sh's summary.txt, the earlier first):

    python3 tools/battery_compare.py /tmp/er_mac_battery28/summary.txt /tmp/er_mac_battery29/summary.txt [--all]

Flagged: a pass that isn't one any more (a fail, or no verdict or result at all: a crash, a time limit); numbers that
aren't there any more; a test of the earlier battery's that the later one hasn't, by name; a floor or loops test's most
in a frame over 2% and twice what it was, or its pops POPS more and twice as many; a fast dive's frames with under a
fifth of the pattern where there were none, or many more under half; a flight followed again (pilot) with its least
frames a second down by more than a fifth, its longest frame over 50 ms and half again as long (a hitch: a battery's
frame rates alone missed a 97 ms frame in the headset, 14 December 2026), or its frames behind a second longer and half
again as long. --all prints every line's numbers too. Battery-to-battery noise is real: a flag is a line to look at,
not a verdict."""
import re
import sys


# The fewest pops more than before that are worth a look
POPS = 3


def load(path):
    """Each line's (map, test) and what it says, a test's several lines (a pilot's runs) in order"""
    out = {}
    for line in open(path):
        m = re.match(r'(\S+) (\S+?)( \S+)?: (.*)', line)
        if not m or m.group(1) in ('mac', 'headset') and m.group(2) in ('battery', 'settings'):
            continue
        out.setdefault((m.group(1), m.group(2) + (m.group(3) or '')), []).append(m.group(4))
    return out


def settings(path):
    """The battery's settings line, if it has one (tools/quest_battery.sh's: the user's own, copied)"""
    for line in open(path):
        if line.startswith('headset settings: '):
            return line.strip()[len('headset settings: '):]
    return None


def numbers(s):
    n = {'pass': 'PASS' in s, 'fail': 'FAIL' in s}
    for pattern, name in [(r'(\d+) pops in', 'pops'), (r'the most ([\d.]+) of the picture', 'most'),
                          (r'(\d+) with under a fifth', 'fifth'), (r'(\d+) of \d+ frames with under half', 'half'),
                          (r'least ([\d.]+)', 'least'), (r'longest frame ([\d.]+) ms', 'longest'),
                          (r'the frames ([\d.]+) s', 'behind')]:
        m = re.search(pattern, s)
        if m:
            n[name] = float(m.group(1))
    return n


def flags(test, a, b):
    out = []
    if a['pass'] and (b['fail'] or not b['pass']):
        out.append('PASS to ' + ('FAIL' if b['fail'] else 'no verdict'))
    # (one with numbers and no verdict: a pilot's flight that couldn't be followed again, flights.sh's REPLAY FAIL)
    elif b['fail'] and not a['fail']:
        out.append('GONE: a FAIL now')
    # (a crash or a time limit before its figures: the line has none, and there was nothing to hold side by side)
    gone = [] if b['fail'] else [name for name in a if name not in b]
    if gone:
        out.append('GONE: ' + ', '.join(gone))
    if 'most' in a and 'most' in b and b['most'] > 0.02 and b['most'] > 2 * a['most']:
        out.append(f"most in a frame {a['most']:.4f} to {b['most']:.4f}")
    if 'pops' in a and 'pops' in b and b['pops'] >= max(a['pops'] + POPS, 2 * a['pops']):
        out.append(f"pops {a['pops']:.0f} to {b['pops']:.0f}")
    if b.get('fifth', 0) > 0 and a.get('fifth', 0) == 0:
        out.append(f"{b['fifth']:.0f} frames under a fifth (none)")
    if 'half' in a and 'half' in b and b['half'] > max(10, 2 * a['half']):
        out.append(f"under half {a['half']:.0f} to {b['half']:.0f}")
    if 'least' in a and 'least' in b and b['least'] < 0.8 * a['least']:
        out.append(f"least frames a second {a['least']:.1f} to {b['least']:.1f}")
    if 'longest' in a and 'longest' in b and b['longest'] > 50 and b['longest'] > 1.5 * a['longest']:
        out.append(f"HITCH: longest frame {a['longest']:.0f} to {b['longest']:.0f} ms")
    if 'behind' in a and 'behind' in b and b['behind'] > a['behind'] + 1 and b['behind'] > 1.5 * a['behind']:
        out.append(f"frames behind {a['behind']:.1f} to {b['behind']:.1f} s")
    return out


def main():
    paths = [x for x in sys.argv[1:] if not x.startswith('--')]
    if len(paths) != 2:
        sys.exit(__doc__)
    show_all = '--all' in sys.argv
    old, new = load(paths[0]), load(paths[1])
    # (frame rates compare only between batteries flown with the same settings: say when they weren't)
    was, now = settings(paths[0]), settings(paths[1])
    if was != now:
        print(f"SETTINGS DIFFER: {was or 'not recorded'} -> {now or 'not recorded'}: frame rates don't compare")
    flagged = 0
    for key, lines in new.items():
        for i, line in enumerate(lines):
            before = old.get(key, [None] * len(lines))
            if i >= len(before) or before[i] is None:
                # (a line the earlier battery hadn't: a fail flagged, as Godot's errors in a log are)
                if 'FAIL' in line:
                    flagged += 1
                    print(f"{key[0]:<26} {key[1][:34]:<34} [{i}] new FAIL: {line[:100]}")
                elif show_all:
                    print(f"{key[0]} {key[1]} [{i}]: new")
                continue
            # (a pilot's first line is the flight as flown: the same numbers in both)
            if 'pilot' in key[1] and i == 0:
                continue
            a, b = numbers(before[i]), numbers(line)
            found = flags(key[1], a, b)
            if found:
                flagged += 1
            if found or show_all:
                # (without a result, what it says instead)
                says = f": {line[:100]}" if any(flag.startswith(('PASS to', 'GONE')) for flag in found) else ''
                print(f"{key[0]:<26} {key[1][:34]:<34} [{i}] {'; '.join(found) if found else ''}{says}")
    # The earlier battery's that the later one hasn't: one that stopped halfway, or flew fewer. (A line of errors that's
    # gone is what a mend looks like, and the pilot's flights are each time's newest)
    for key, lines in old.items():
        missing = len(lines) - len(new.get(key, []))
        if missing > 0 and not key[1].endswith((' errors', ' failed', ' ended')) and not key[1].startswith('pilot'):
            flagged += 1
            print(f"{key[0]:<26} {key[1][:34]:<34} NOT IN THE LATER ONE{f' ({missing} of its lines)' if len(lines) > 1 else ''}: {lines[-1][:100]}")
    print(f"{flagged} lines flagged of {sum(len(v) for v in new.values())}")


if __name__ == '__main__':
    main()
