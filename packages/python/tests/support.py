"""The shared conformance suite in `fixtures/` at the repository root, and the documentation."""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import cast

from json_to_prql import Options, ValidationError

REPOSITORY_ROOT = Path(__file__).resolve().parents[3]


@dataclass(frozen=True)
class Fixture:
    name: str
    text: str
    """`input.json` as it is on disk."""
    options: Options | None
    expected_prql: str | None
    expected_errors: list[dict[str, str]] | None

    @property
    def input(self) -> object:
        """`input.json` decoded; a new value on every access."""
        return json.loads(self.text)


def _read(path: Path) -> str | None:
    return path.read_text(encoding="utf-8") if path.exists() else None


def load_fixtures() -> list[Fixture]:
    fixtures: list[Fixture] = []
    for area in sorted(path for path in (REPOSITORY_ROOT / "fixtures").iterdir() if path.is_dir()):
        for case in sorted(path for path in area.iterdir() if path.is_dir()):
            text = _read(case / "input.json")
            assert text is not None, f"{case} has no input.json"
            options = _read(case / "options.json")
            errors = _read(case / "expected-errors.json")
            fixtures.append(
                Fixture(
                    name=f"{area.name}/{case.name}",
                    text=text,
                    options=None if options is None else cast(Options, json.loads(options)),
                    expected_prql=_read(case / "expected.prql"),
                    expected_errors=None if errors is None else json.loads(errors),
                )
            )
    return fixtures


def summary(errors: list[ValidationError]) -> list[dict[str, str]]:
    """The part of the errors that every library must agree on."""
    return [{"code": error.code, "path": error.path} for error in errors]
