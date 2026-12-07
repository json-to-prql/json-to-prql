"""Checks what would be published: `uv run python scripts/check_dist.py`, after `uv build`.

The wheel and the source distribution in `dist/` may hold the library, the README and the license,
and nothing else: no tests, no fixtures. The package declares no runtime dependency.
"""

import re
import sys
import tarfile
import zipfile
from email.parser import Parser
from importlib.metadata import version as installed_version
from pathlib import Path

PACKAGE = Path(__file__).resolve().parents[1]
MODULE = "json_to_prql"
SOURCE = re.compile(
    rf"{MODULE}/(?:[A-Za-z_][A-Za-z0-9_]*/)*(?:[A-Za-z_][A-Za-z0-9_]*\.py|py\.typed)"
)


def _only(pattern: str) -> Path:
    found = sorted((PACKAGE / "dist").glob(pattern))
    if len(found) != 1:
        raise SystemExit(f"expected exactly one dist/{pattern}, found {len(found)}: run `uv build`")
    return found[0]


def _wheel(path: Path, base: str, problems: list[str]) -> str:
    info = f"{base}.dist-info"
    allowed = {f"{info}/{name}" for name in ("METADATA", "WHEEL", "RECORD", "licenses/LICENSE")}
    with zipfile.ZipFile(path) as wheel:
        names = [name for name in wheel.namelist() if not name.endswith("/")]
        metadata = wheel.read(f"{info}/METADATA").decode("utf-8")
    for name in names:
        if name not in allowed and SOURCE.fullmatch(name) is None:
            problems.append(f"unexpected file in the wheel: {name}")
    for name in (*allowed, f"{MODULE}/__init__.py", f"{MODULE}/py.typed"):
        if name not in names:
            problems.append(f"missing from the wheel: {name}")
    return metadata


def _sdist(path: Path, base: str, problems: list[str]) -> None:
    required = {f"{base}/{name}" for name in ("PKG-INFO", "pyproject.toml", "README.md", "LICENSE")}
    # The build backend keeps the manifest as it was written next to the one it normalizes.
    allowed = {*required, f"{base}/pyproject.toml.orig"}
    with tarfile.open(path) as sdist:
        names = [member.name for member in sdist.getmembers() if member.isfile()]
    for name in names:
        if name not in allowed and SOURCE.fullmatch(name.removeprefix(f"{base}/src/")) is None:
            problems.append(f"unexpected file in the source distribution: {name}")
    for name in (*required, f"{base}/src/{MODULE}/__init__.py"):
        if name not in names:
            problems.append(f"missing from the source distribution: {name}")


def main() -> int:
    name = "json-to-prql"
    version = installed_version(name)
    base = f"{MODULE}-{version}"
    problems: list[str] = []
    wheel = _only("*.whl")
    sdist = _only("*.tar.gz")
    if wheel.name != f"{base}-py3-none-any.whl":
        problems.append(f"unexpected wheel name: {wheel.name}")
    if sdist.name != f"{base}.tar.gz":
        problems.append(f"unexpected source distribution name: {sdist.name}")
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1

    metadata = Parser().parsestr(_wheel(wheel, base, problems))
    _sdist(sdist, base, problems)
    if metadata["Name"] != name or metadata["Version"] != version:
        problems.append("the metadata does not match pyproject.toml")
    if metadata.get_all("Requires-Dist"):
        problems.append("the package must have no runtime dependency")
    description = metadata.get_payload()
    if not (isinstance(description, str) and description.startswith("# json-to-prql")):
        problems.append("the README is not the description of the package")

    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"{name}=={version}: {wheel.name}, {sdist.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
