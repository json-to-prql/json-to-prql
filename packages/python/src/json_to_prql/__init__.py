"""Turn a JSON query document into PRQL.

    >>> from json_to_prql import to_prql
    >>> to_prql({"source": "employees", "transforms": [{"take": 10}]})
    'from employees\\ntake 10\\n'

Compiling the PRQL to SQL is done with the `prqlc` package.
"""

from ._emit.document import emit_document
from ._errors import JsonToPrqlError, JsonToPrqlOptionsError, Report, ValidationError
from ._generated.constants import ErrorCode
from ._options import AllowedSource, Options, Policy, RequiredFilter
from ._parse.document import document_at
from ._policy.apply import apply_policy
from ._policy.options import read_options
from ._utils import decode

__all__ = [
    "AllowedSource",
    "ErrorCode",
    "JsonToPrqlError",
    "JsonToPrqlOptionsError",
    "Options",
    "Policy",
    "RequiredFilter",
    "ValidationError",
    "to_prql",
    "validate",
]


def _run(input: object, options: Options | None) -> tuple[str | None, list[ValidationError]]:
    settings = read_options(options)
    report = Report()
    value = input
    if isinstance(input, (str, bytes, bytearray)):
        try:
            text = input if isinstance(input, str) else bytes(input).decode("utf-8")
            value = decode.loads(text)
        except ValueError:
            report.add("invalid_document", (), "The input is not valid JSON")
            return None, report.errors()
    document = document_at(value, settings, report)
    if document is None:
        return None, report.errors()
    return emit_document(apply_policy(document, settings), settings), []


def validate(input: object, options: Options | None = None) -> list[ValidationError]:
    """Checks a document without generating anything.

    Args:
        input: JSON text (`str`, or `bytes` in UTF-8), or the already decoded value.
        options: Back-end options. The policy can add errors (for example a table that is not
            allowed).

    Returns:
        Every error found, ordered by path and then by code. Empty when the document is valid.

    Raises:
        JsonToPrqlOptionsError: When `options` is malformed.
    """
    return _run(input, options)[1]


def to_prql(input: object, options: Options | None = None) -> str:
    """Turns a document into PRQL text. Compile the result with `prqlc` to get SQL.

    Args:
        input: JSON text (`str`, or `bytes` in UTF-8), or the already decoded value.
        options: Back-end options: `policy`, `target` and `comments`.

    Raises:
        JsonToPrqlError: When the document is invalid; `error.errors` lists every problem.
        JsonToPrqlOptionsError: When `options` is malformed.
    """
    prql, errors = _run(input, options)
    if prql is None:
        raise JsonToPrqlError(errors)
    return prql
