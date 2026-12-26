"""Tests for board_sync.py. Run: python3 scripts/test_board_sync.py"""

import json
import sys
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).parent))
import board_sync as bs  # noqa: E402

DATES: bs.Schedule = {3: ("2026-12-11", "2027-01-03")}


def item(
    *labels: str, is_pr: bool = False, open: bool = True, association: str = "OWNER"
) -> bs.Item:
    return bs.Item(1, "I_1", is_pr, open, frozenset(labels), "amteb", association)


def test_plain_open_issue_is_ready_at_default_priority() -> None:
    assert bs.desired(item(), DATES) == {
        "Status": "Ready",
        "Priority": "P2",
        "Blocked reason": None,
        "Start date": None,
        "Target date": None,
    }


def test_priority_label_sets_priority_and_highest_wins() -> None:
    assert bs.desired(item("priority:P3", "priority:P0"), DATES)["Priority"] == "P0"


def test_blocked_label_wins_over_in_progress() -> None:
    want = bs.desired(item("status:in-progress", "blocked:needs-mac"), DATES)
    assert want["Status"] == "Blocked" and want["Blocked reason"] == "needs Mac"


def test_open_pr_and_claimed_issue_are_in_progress() -> None:
    assert bs.desired(item(is_pr=True), DATES)["Status"] == "In progress"
    assert bs.desired(item("status:in-progress"), DATES)["Status"] == "In progress"


def test_closed_is_done_and_clears_reason() -> None:
    want = bs.desired(item("blocked:freeze", open=False), DATES)
    assert want == {"Status": "Done", "Blocked reason": None}


def test_milestone_dates_reach_the_item() -> None:
    dated = bs.Item(1, "I_1", False, True, frozenset(), "amteb", "OWNER", milestone=3)
    want = bs.desired(dated, DATES)
    assert (want["Start date"], want["Target date"]) == DATES[3]


def test_schedule_chains_milestones_in_number_order() -> None:
    ms: list[dict[str, Any]] = [
        {"number": 4, "due_on": "2027-01-08T08:00:00Z", "created_at": "2026-11-06T00:00:00Z"},
        {"number": 9, "due_on": None, "created_at": "2026-11-06T00:00:00Z"},
        {"number": 3, "due_on": "2027-01-03T08:00:00Z", "created_at": "2026-11-06T00:00:00Z"},
    ]
    assert bs.schedule(ms) == {3: ("2026-11-06", "2027-01-03"), 4: ("2027-01-03", "2027-01-08")}


def test_outside_prs_stay_off_the_board() -> None:
    assert not bs.is_ours(item(is_pr=True, association="CONTRIBUTOR"))
    assert bs.is_ours(item(association="CONTRIBUTOR"))


def test_every_blocked_label_maps_to_a_field_option() -> None:
    assert set(bs.BLOCKED.values()) == set(bs.FIELDS["Blocked reason"])


def test_unknown_blocked_label_still_blocks_as_other() -> None:
    want = bs.desired(item("blocked:vendor"), DATES)
    assert want["Status"] == "Blocked" and want["Blocked reason"] == "other"


def test_out_of_range_priority_falls_back_to_default() -> None:
    assert bs.desired(item("priority:P4"), DATES)["Priority"] == "P2"


class FakeGitHub:
    """Answers setup's queries for a board whose Status lacks Blocked."""

    def __init__(
        self, option_ids: bool, link_refused: bool = False, text_reason: bool = False
    ) -> None:
        self.option_ids = option_ids
        self.link_refused = link_refused
        self.text_reason = text_reason
        self.updates: list[Any] = []

    def graphql(self, query: str, **variables: Any) -> Any:
        if "projectsV2(" in query:
            page = {"pageInfo": {"hasNextPage": False}, "nodes": [{"number": 7, "title": "B"}]}
            return {"repositoryOwner": {"projectsV2": page}}
        if "projectV2(number" in query:
            have = [
                {"id": f"S{i}", "name": n, "color": "BLUE", "description": ""}
                for i, n in enumerate(["Ready", "In progress", "Review", "Done"])
            ]
            fields = [
                {"id": "F1", "name": "Status", "options": have},
                {"id": "F2", "name": "Priority", "options": [{"name": p} for p in bs.PRIORITY]},
                {
                    "id": "F3",
                    "name": "Blocked reason",
                    "options": [{"name": r} for r in bs.BLOCKED.values()],
                },
                {"id": "F4", "name": "Start date", "dataType": "DATE"},
                {"id": "F5", "name": "Target date", "dataType": "DATE"},
            ]
            if self.text_reason:
                fields[2] = {"id": "F3", "name": "Blocked reason", "dataType": "TEXT"}
            project = {"id": "P", "url": "u", "fields": {"nodes": fields}}
            return {"repositoryOwner": {"projectV2": project}}
        if "repository(owner" in query:
            return {"repository": {"id": "R"}}
        if "linkProjectV2ToRepository" in query and self.link_refused:
            raise SystemExit("GraphQL error: link refused")
        if "__type" in query:
            names = ["name", "color", "description"] + (["id"] if self.option_ids else [])
            return {"__type": {"inputFields": [{"name": n} for n in names]}}
        if "updateProjectV2Field" in query:
            self.updates.append(variables)
        return {}


def test_setup_keeps_existing_option_ids_when_appending() -> None:
    gh = FakeGitHub(option_ids=True)
    bs.setup(gh, "o", "B", "o/r")  # type: ignore[arg-type]
    [update] = gh.updates
    assert [o.get("id") for o in update["o"]] == ["S0", "S1", "S2", "S3", None]
    assert update["o"][-1]["name"] == "Blocked"


def test_setup_refuses_to_rebuild_options_without_ids() -> None:
    gh = FakeGitHub(option_ids=False)
    try:
        bs.setup(gh, "o", "B", "o/r")  # type: ignore[arg-type]
    except SystemExit as err:
        assert "Blocked" in str(err)
    else:
        raise AssertionError("setup rebuilt options it could not keep")
    assert gh.updates == []


def test_setup_goes_on_when_github_refuses_the_repo_link() -> None:
    gh = FakeGitHub(option_ids=True, link_refused=True)
    assert bs.setup(gh, "o", "B", "o/r") == 0  # type: ignore[arg-type]
    [update] = gh.updates
    assert update["o"][-1]["name"] == "Blocked"


def test_unknown_owner_is_named() -> None:
    class NoOwner:
        def graphql(self, query: str, **variables: Any) -> Any:
            return {"repositoryOwner": None}

    try:
        bs.project_number(NoOwner(), "nobody", "B")  # type: ignore[arg-type]
    except SystemExit as err:
        assert "nobody" in str(err)
    else:
        raise AssertionError("missing owner was not reported")


def test_setup_refuses_a_same_named_field_of_another_type() -> None:
    gh = FakeGitHub(option_ids=True, text_reason=True)
    try:
        bs.setup(gh, "o", "B", "o/r")  # type: ignore[arg-type]
    except SystemExit as err:
        assert "Blocked reason" in str(err)
    else:
        raise AssertionError("setup accepted a text field as single select")
    assert gh.updates == []


def test_project_query_reads_every_field_kind() -> None:
    # An iteration field matches neither concrete fragment; only the common interface names it.
    assert "... on ProjectV2FieldCommon { id name dataType }" in bs.PROJECT_Q

class FlakyGitHub(bs.GitHub):
    """Answers each send from a script of (status, headers, body), and records the waits."""

    def __init__(self, answers: list[tuple[int, dict[str, str], Any]]) -> None:
        super().__init__("t")
        self.answers = answers
        self.waits: list[float] = []

    def send(self, method: str, path: str, data: bytes | None) -> tuple[int, Any, str]:
        status, headers, body = self.answers.pop(0)
        return status, headers, json.dumps(body)

    def run(self, call: Callable[[], Any]) -> Any:
        real, bs.time.sleep = bs.time.sleep, self.waits.append
        try:
            return call()
        finally:
            bs.time.sleep = real


GENERIC = {"errors": [{"message": "Something went wrong while executing your query."}]}
LIMITED = {"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}


def test_every_kind_of_failure_shares_one_budget() -> None:
    kinds = [(200, {}, GENERIC), (502, {}, "bad gateway")]
    gh = FlakyGitHub([kinds[i % 2] for i in range(3)] + [(200, {}, {"data": {"ok": 1}})])
    assert gh.run(lambda: gh.graphql("q")) == {"ok": 1} and gh.waits == [5, 10, 20]
    gh = FlakyGitHub([kinds[i % 2] for i in range(100)])
    try:
        gh.run(lambda: gh.graphql("q"))
    except SystemExit:
        assert len(gh.answers) == 100 - bs.ATTEMPTS
    else:
        raise AssertionError("endless failures passed")


def test_a_rate_limit_waits_as_long_as_github_says() -> None:
    reset = {"X-RateLimit-Remaining": "0", "X-RateLimit-Reset": str(int(time.time()) + 90)}
    gh = FlakyGitHub(
        [(200, {"Retry-After": "7"}, LIMITED), (200, reset, LIMITED), (200, {}, {"data": 1})]
    )
    assert gh.run(lambda: gh.graphql("q")) == 1
    assert gh.waits[0] == 7 and 85 <= gh.waits[1] <= 91


def test_graphql_does_not_retry_a_bad_query() -> None:
    bad = {"errors": [{"type": "INVALID", "message": "Field 'x' doesn't exist"}]}
    gh = FlakyGitHub([(200, {}, bad)] * 2)
    try:
        gh.run(lambda: gh.graphql("q"))
    except SystemExit as err:
        assert "doesn't exist" in str(err)
    else:
        raise AssertionError("a bad query passed")
    assert len(gh.answers) == 1


def test_a_write_counts_though_the_next_one_fails() -> None:
    board = object.__new__(bs.Board)
    gh = FlakyGitHub([(200, {}, {"data": {}}), (404, {}, "gone")])
    board.gh, board.id, board.writes = gh, "P", 0
    board.fields = {n: (n, {"Ready": "r", "P1": "1"}) for n in ("Status", "Priority")}
    want: dict[str, str | None] = {"Status": "Ready", "Priority": "P1"}
    try:
        gh.run(lambda: board.apply(5, "PVTI_1", {}, want))
    except SystemExit:
        assert board.writes == 1
    else:
        raise AssertionError("the failed write passed")


def test_items_read_only_the_synced_fields() -> None:
    node = {
        "id": "PVTI_1",
        "content": {"number": 5, "state": "OPEN", "repository": {"nameWithOwner": "o/r"}},
        "f0": {"name": "Ready"},
        "f1": {},
        "f2": None,
        "d0": {"date": "2026-12-11"},
        "d1": None,
    }
    page = {"node": {"items": {"pageInfo": {"hasNextPage": False}, "nodes": [node]}}}
    board = object.__new__(bs.Board)
    board.gh = FlakyGitHub([(200, {}, {"data": page})])
    board.id = "P"
    assert board.items("o/r") == {
        5: ("PVTI_1", {"state": "OPEN", "Status": "Ready", "Start date": "2026-12-11"})
    }
    assert "fieldValues(" not in bs.ITEMS_Q

if __name__ == "__main__":
    tests = [f for n, f in sorted(globals().items()) if n.startswith("test_")]
    for t in tests:
        t()
    print(f"{len(tests)} passed")
