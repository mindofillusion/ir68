"""Exercise the CLI admission logic. Compare exact limits and one-cycle misses."""

from pathlib import Path
import tempfile, json
from ir23c import emit, BudgetError


def run():
    limits = json.loads(Path("budgets.json").read_bytes())
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)

        def trial(spec, profile="auto", entries=()):
            return emit(
                Path("examples/ports.ll"),
                root,
                entries,
                profile,
                assemble=False,
                budget=spec,
            )

        check = trial(limits)["functions"]
        assert set(check) == set(limits)
        assert all(m["budget"]["slack"] == 0 for m in check.values())
        assert check["dial_art"]["budget"]["selected"] == "speed"
        assert (
            trial({"dial_art": {"cycles": 82}})["functions"]["dial_art"]["budget"][
                "selected"
            ]
            == "size"
        )
        negatives = [
            ({k: dict(v, cycles=v["cycles"] - 1)}, "auto", ())
            for k, v in limits.items()
        ]
        negatives.extend(
            [
                ({"visible": {"cycles": 1816}}, "speed", ()),
                ({"visible": {"cycles": 1816, "callback": -1}}, "speed", ()),
                ({"visible": {"cycles": 1816, "callback": 41}}, "speed", ()),
                ({"dial_art": {"cycles": 48}}, "size", ()),
                ({"dial_art": {"cycles": 48, "callback": 40}}, "auto", ()),
                ({"dial_art": {"cycles": True}}, "auto", ()),
                ({}, "auto", ()),
                (limits, "auto", ["dial_y"]),
            ]
        )
        for args in negatives:
            before = (root / "abi.json").read_bytes()
            try:
                trial(*args)
            except BudgetError:
                pass
            else:
                raise AssertionError(args)
            assert (root / "abi.json").read_bytes() == before
        record = dict(
            rejected=len(negatives), accepted={k: m["budget"] for k, m in check.items()}
        )
        print(record)
        Path("build").mkdir(exist_ok=True)
    Path("build/budget23.json").write_text(json.dumps(record, indent=2))


if __name__ == "__main__":
    run()
