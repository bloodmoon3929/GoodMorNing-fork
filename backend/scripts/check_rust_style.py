"""Checks backend/api against the team rules: no `else`, functions under 15 lines.

Usage: python backend/scripts/check_rust_style.py
"""
import re
import sys
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[1] / 'api'
MAXIMUM_FUNCTION_LINES = 15
FUNCTION_START = re.compile(r'^\s*(pub(\([^)]*\))?\s+)?(const\s+)?(async\s+)?fn\s+(\w+)')


def strip_strings_and_comments(line):
    line = re.sub(r'"(\\.|[^"\\])*"', '""', line)
    return line.split('//', 1)[0]


def function_lengths(lines):
    index = 0
    while index < len(lines):
        match = FUNCTION_START.match(lines[index])
        if not match or '{' not in ''.join(lines[index:index + 8]):
            index += 1
            continue
        depth, start, body_started = 0, index, False
        while index < len(lines):
            code = strip_strings_and_comments(lines[index])
            depth += code.count('{') - code.count('}')
            body_started = body_started or '{' in code
            index += 1
            if body_started and depth <= 0:
                break
        yield match.group(5), start + 1, index - start - 2


def main():
    problems = []
    for path in sorted(SOURCE.rglob('*.rs')):
        if 'target' in path.parts:
            continue
        lines = path.read_text(encoding='utf-8').splitlines()
        relative = path.relative_to(SOURCE)
        in_tests = False
        for number, line in enumerate(lines, 1):
            in_tests = in_tests or line.strip() == '#[cfg(test)]'
            if re.search(r'\belse\b', strip_strings_and_comments(line)):
                problems.append(f'{relative}:{number}: uses else')
        for name, start, body in function_lengths(lines):
            test_code = any(l.strip() == '#[cfg(test)]' for l in lines[:start]) or path.parent.name == 'tests'
            if body >= MAXIMUM_FUNCTION_LINES and not test_code:
                problems.append(f'{relative}:{start}: fn {name} has {body} lines (limit {MAXIMUM_FUNCTION_LINES - 1})')
    print('\n'.join(problems) or 'Rust style rules: OK')
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main())
