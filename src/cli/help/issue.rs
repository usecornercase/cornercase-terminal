pub(in crate::cli) const ISSUE_LIST_HELP: &str =
    "A tracker that fails does not stop the others: it is named on stderr with its reason, its cached
list is still printed (with --json, its entry in sources has an error), and the command exits 3
after listing the others. Each line ends with the project of a GitHub or GitLab issue (- for
another tracker's).

--query sends the text to each tracker's own search: GitHub's search syntax through gh (a word,
label:bug, sort:updated-desc), GitLab's title and description, Shortcut's search with its
operators, Linear's title or description, Jira's text ~ and Plane's search. Asana has no search
for its lists, so cornercase filters the tasks it lists (up to ten pages of each) by key, title,
state, labels and people, and says so on stderr. A search or a later page is never cached;
--cached --query filters the list the server holds. With --json each entry of sources says
\"search\": \"tracker\" or \"local\".

Lists come in pages of 100. With --json, a tracker that has more gives \"next\" in its entry of
sources, and stderr names the command for it; --after NEXT with the same --source, --project and
filters prints the page after it. GitHub and GitLab give a next when a page came full, so the last
one can be empty, and GitHub stops at 1,000 issues; Asana has no pages.

--all-projects lists every open project at once: each account tracker (Shortcut, Linear, Jira,
Plane, Asana) once, and GitHub or GitLab once per project, each issue with its project.

Examples:
  cornercase issue list --query login --json
  cornercase issue list --source github --after 100 --json
  cornercase issue list --all-projects --json";
