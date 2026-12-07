"""Errors: what the public functions report and raise."""

from collections.abc import Sequence
from dataclasses import dataclass

from ._generated.constants import ErrorCode

PathSegment = str | int
Path = tuple[PathSegment, ...]


@dataclass(frozen=True, slots=True)
class ValidationError:
    """One problem found in a document.

    `code` is stable and identical in every json-to-prql library. `path` is a JSON Pointer
    (RFC 6901) into the document. `message` is English text for developers.
    """

    code: ErrorCode
    path: str
    message: str


class JsonToPrqlError(Exception):
    """Raised by `to_prql` when the document is invalid.

    `errors` carries every problem, not only the first.
    """

    errors: list[ValidationError]

    def __init__(self, errors: Sequence[ValidationError]) -> None:
        self.errors = list(errors)
        if self.errors:
            first = self.errors[0]
            more = f" (and {len(self.errors) - 1} more)" if len(self.errors) > 1 else ""
            message = f'{first.message} at "{first.path}"{more}'
        else:
            message = "Invalid document"
        super().__init__(message)


class JsonToPrqlOptionsError(Exception):
    """Raised when the `options` given by the back end are malformed. A programming error."""


def pointer(path: Path) -> str:
    return "".join(f"/{str(segment).replace('~', '~0').replace('/', '~1')}" for segment in path)


class Report:
    """Collects errors and returns them in the order the spec defines: by path, then by code."""

    def __init__(self) -> None:
        self._found: dict[tuple[str, str], ValidationError] = {}

    def add(self, code: ErrorCode, path: Path, message: str) -> None:
        error = ValidationError(code, pointer(path), message)
        self._found.setdefault((error.path, code), error)

    @property
    def failed(self) -> bool:
        return bool(self._found)

    def errors(self) -> list[ValidationError]:
        # Python compares strings by code point, which is the order the spec asks for.
        return sorted(self._found.values(), key=lambda error: (error.path, error.code))
