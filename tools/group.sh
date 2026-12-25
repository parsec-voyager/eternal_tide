#!/bin/bash
# group.sh <what>: several finished pull requests tested as one. GitHub joins them onto main and runs everything on the
# join once, where each alone took it all, and main again after each merge (.github/workflows/group.yml). Then each is
# merged by itself, squashed as always.
#   start [-t "<the game's tests>"] <pull request> ...
#          the join tried here first (its conflicts, in seconds), then begun at GitHub; its run's address. The pull
#          requests in the order they'll be merged, three to five of them, or one alone: that's everything for the one.
#          -t: only these of the game's tests, by name, and no Rust test: for a group that failed (below).
#   counts <run> <pull request>
#          whether the group's result holds for this one as things are now, and if not why: exit 0 or 1. It holds when
#          - the run passed;
#          - the pull request is as it was in the run, and none of those joined before it is left out or changed since;
#          - what main has gained since, but for the group's own, changes no file of code this one does. (What it builds
#            on without changing it, no script knows: those commits are named, and a look at them is yours.)
#   join <pull request> ...   GitHub's part: they're joined onto this checkout's commit, a commit for each. Here it's a
#          way to a checkout with all of them in.
#   passed <the commit before them>   GitHub's too: remembers what passed, so that main doesn't run it again.
#   name <commit>   the name it's remembered by: refs/passed/ and a number for the commit's files, but for notes (*.md),
#          which nothing here reads. So a note merged in between makes no difference.
#
# A group that fails: the tests that failed are named in the run. Begin one with each half, `-t` with those names, and
# halve again the half that fails. The whole of the other tests having passed on the whole group, a half that passes
# these is as good as a group that passed; the one at fault is mended, and goes with the next group.
#
# Needs gh signed in. A stranger's pull request (a fork's) goes into one only after its code has been read: it's built
# and run beside the others, and leaves what it built in the caches main's runs start from.
set -euo pipefail
usage() { sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p;}' "$0"; exit 2; }
what=${1:-}
[ -n "$what" ] && shift || usage
url=$(git remote get-url origin)
repo=$(sed -E 's#^.*github\.com[:/]##; s#\.git$##' <<< "$url")
api() { gh api "repos/$repo/$1" "${@:2}"; }

# By the files, not the commit: merged in their order, main has these very files after each of them
name() {
  local files
  files=$(git ls-tree -r --full-tree "$1") || return 1
  echo "refs/passed/$(grep -v '\.md$' <<< "$files" | git hash-object --stdin)"
}

# In the checkout it's run in: each pull request's changes as one commit, its message `<title> (#<number>)` and the
# commit it was at
join() {
  local number head title said
  # (git asks for a name before it merges, too, and GitHub's machine has none)
  local -x GIT_AUTHOR_NAME=group GIT_AUTHOR_EMAIL=group@localhost GIT_COMMITTER_NAME=group GIT_COMMITTER_EMAIL=group@localhost
  for number in "$@"; do
    IFS=$'\t' read -r head title < <(api "pulls/$number" -q 'if .state == "open" and (.draft | not) then [.head.sha, .title] | @tsv else empty end') ||
      { echo "#$number isn't open, or is a draft"; return 1; }
    git fetch -q origin "$head"
    # (GitHub lets no run push a change to a workflow, and a group would run main's anyway)
    if ! git diff --quiet "HEAD...$head" -- .github/workflows; then
      echo "#$number ($title) changes a workflow: it can't be in a group, its own run tries it"
      return 1
    fi
    if ! said=$(git merge -q --squash "$head" 2>&1); then
      if [ -n "$(git diff --name-only --diff-filter=U)" ]; then
        echo "#$number ($title) has a conflict with main or with those before it, in:"
        git diff --name-only --diff-filter=U | sed 's/^/  /'
      else
        echo "#$number ($title) can't be joined: $said"
      fi
      git reset -q --merge
      return 1
    fi
    if git diff --cached --quiet; then echo "#$number changes nothing here: is it in already?"; return 1; fi
    git commit -q --no-verify -m "$title (#$number)" -m "at $head"
    echo "#$number at ${head:0:7}: $title"
  done
}

case $what in
  start)
    tests=
    if [ "${1:-}" = -t ]; then tests=${2:?the names of the tests}; shift 2; fi
    [ $# -gt 0 ] || usage
    try=$(mktemp -d)
    trap 'rm -rf "$try"' EXIT
    git clone -q "$url" "$try/join"
    (cd "$try/join" && join "$@")
    # (by the list as it is with them all in)
    [ -z "$tests" ] || TESTS=$tests python3 "$try/join/tools/what_to_run.py" workflow_dispatch > /dev/null
    before=$(api "actions/workflows/group.yml/runs?per_page=1" -q '.workflow_runs[0].id // 0')
    api actions/workflows/group.yml/dispatches -X POST -f ref=main -f "inputs[prs]=$*" -f "inputs[tests]=$tests" > /dev/null
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      sleep 3
      run=$(api "actions/workflows/group.yml/runs?per_page=1" -q '.workflow_runs[0].id // 0')
      [ "$run" != "$before" ] && { echo "begun: https://github.com/$repo/actions/runs/$run"; exit 0; }
    done
    echo "asked for, but GitHub shows no run yet: https://github.com/$repo/actions/workflows/group.yml"
    ;;
  join)
    [ $# -gt 0 ] || usage
    join "$@"
    ;;
  passed)
    # Only the name counts. What it points to is main's newest files under today's date: a joined commit has the
    # workflows as main had them when the group began, and GitHub refuses a run's push of any that aren't as main has
    # them now. (-f: a group that begins as one before it did has the same files, so the same name)
    git fetch -q origin main
    note=$(GIT_AUTHOR_NAME=group GIT_AUTHOR_EMAIL=group@localhost GIT_COMMITTER_NAME=group \
      GIT_COMMITTER_EMAIL=group@localhost git commit-tree -p FETCH_HEAD -m "passed in a group" "FETCH_HEAD^{tree}")
    for commit in $(git rev-list "${1:?the commit before them}..HEAD"); do
      ref=$(name "$commit")
      git push -qf origin "$note:$ref"
    done
    # (what's a month old goes: the names, and with them the commits that nothing else has)
    git fetch -q origin '+refs/passed/*:refs/passed/*' 'refs/groups/*:refs/groups/*'
    old=$(git for-each-ref --format='%(committerdate:unix) %(refname)' refs/passed refs/groups |
      awk -v before="$(($(date +%s) - 30 * 86400))" '$1 < before { print $2 }')
    [ -z "$old" ] || git push -q --delete origin $old
    ;;
  name)
    name "${1:?a commit}"
    ;;
  counts)
    run=${1:?the run\'s number} number=${2:?the pull request\'s}
    try=$(mktemp -d)
    trap 'rm -rf "$try"' EXIT
    git clone -q "$url" "$try/repo"
    cd "$try/repo"
    no=
    not() { echo "doesn't count for #$number: $1"; no=1; }
    IFS=$'\t' read -r state title < <(api "actions/runs/$run" -q '[.conclusion // .status, .display_title] | @tsv')
    [ "$state" = success ] || not "the run is \"$state\""
    git fetch -q origin "refs/groups/$run" || { echo "no group $run"; exit 1; }
    joined=$(git rev-parse FETCH_HEAD)
    base=$(git merge-base "$joined" origin/main)
    # A commit's pull request, by the end of its title; a pull request's files of code (notes and TODO.md aren't)
    of() { git log -1 --format=%s "$1" | sed -nE 's/.*\(#([0-9]+)\)$/\1/p'; }
    code() { git diff --name-only "$1^" "$1" | grep -vE '\.md$|^docs/' | sort || true; }
    members=" " mine=
    for commit in $(git rev-list --reverse "$base..$joined"); do
      member=$(of "$commit")
      members+="$member "
      [ -n "$mine" ] && continue
      IFS=$'\t' read -r head merged open < <(api "pulls/$member" -q '[.head.sha, (.merged_at != null), (.state == "open")] | @tsv')
      then=$(git log -1 --format=%b "$commit" | sed -n 's/^at //p')
      if [ "$member" = "$number" ]; then
        mine=$commit
        [ "$head" = "$then" ] || not "it was at ${then:0:7} there and is at ${head:0:7} now"
      elif [ "$merged" = false ]; then
        not "#$member was joined before it and isn't merged$([ "$open" = true ] || echo ", but closed")"
      elif [ "$head" != "$then" ]; then
        not "#$member, joined before it, was merged at ${head:0:7} and flown at ${then:0:7}"
      fi
    done
    [ -n "$mine" ] || { echo "#$number wasn't in it: $title"; exit 1; }
    for commit in $(git rev-list --reverse "$base..origin/main"); do
      [[ $members == *" $(of "$commit") "* ]] && continue
      [ -n "$(code "$commit")" ] || continue
      same=$(comm -12 <(code "$mine") <(code "$commit"))
      if [ -n "$same" ]; then
        not "main has gained \"$(git log -1 --format=%s "$commit")\", which changes $(tr '\n' ' ' <<< "$same")too"
      else
        echo "look whether it builds on this, new on main since: $(git log -1 --format='%h %s' "$commit")"
      fi
    done
    [ -z "$no" ] || exit 1
    case $title in
      *"only: "*) echo "counts for #$number, for these tests alone: ${title#*only: }. The others have to have passed on the whole group" ;;
      *) echo "counts for #$number: merge it, squashed" ;;
    esac
    ;;
  *) usage ;;
esac
