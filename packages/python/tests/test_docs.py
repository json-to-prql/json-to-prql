"""The examples of the documentation are reproduced exactly."""

import json
import re
from typing import NamedTuple, cast

import pytest

from json_to_prql import Options, to_prql

from .support import REPOSITORY_ROOT

# A ```json block that is a document, directly followed by a ```prql block, is an example the
# library must reproduce exactly. `<!-- options: {...} -->` before the pair gives the options.
EXAMPLE = re.compile(
    r"(?:<!-- options: (.+?) -->\n)?"
    r"```json\n((?:(?!```).)*)```\n"
    r"```prql\n((?:(?!```).)*)```",
    re.DOTALL,
)

PAGES = [
    "README.md",
    "packages/python/README.md",
    *sorted(f"spec/v1/{page.name}" for page in (REPOSITORY_ROOT / "spec/v1").glob("*.md")),
]


class Example(NamedTuple):
    name: str
    options: Options | None
    document: str
    prql: str


def _examples() -> list[Example]:
    examples = []
    for page in PAGES:
        content = (REPOSITORY_ROOT / page).read_text(encoding="utf-8")
        for index, match in enumerate(EXAMPLE.finditer(content), start=1):
            options = match.group(1)
            examples.append(
                Example(
                    name=f"{page} #{index}",
                    options=None if options is None else cast(Options, json.loads(options)),
                    document=match.group(2),
                    prql=match.group(3),
                )
            )
    return examples


EXAMPLES = _examples()


def test_finds_the_examples() -> None:
    assert len(EXAMPLES) > 15
    assert sum(example.name.startswith("packages/python/README.md") for example in EXAMPLES) == 2


@pytest.mark.parametrize("example", EXAMPLES, ids=[example.name for example in EXAMPLES])
def test_example(example: Example) -> None:
    assert to_prql(example.document, example.options) == example.prql
    assert to_prql(json.loads(example.document), example.options) == example.prql
