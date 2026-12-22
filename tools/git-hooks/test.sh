#!/usr/bin/env zsh
# Tests tools/git-hooks/pre-push and pre-commit on throwaway repos (an origin and a clone, the hooks installed by
# core.hooksPath), in a few seconds: what a push or a commit passes and what it's refused for. Run it after editing
# either hook. Prints a line per
# check, and exits 1 if any failed.
here=${0:A:h}
tmp=$(mktemp -d)
trap 'rm -rf $tmp' EXIT
integer failed=0
check() {  # name, the push's or commit's expected outcome (pass/refused), the command's output, its exit status
  local got=pass
  (( $4 )) && got=refused
  if [[ $got == $2 ]]; then print -r -- "ok    $1"; else print -r -- "FAIL  $1: $got ($3)"; failed+=1; fi
}
today=$(date +%F)
pd=ProtonDrive  # (put together here, so this file holds no folder's full name itself)
old=$(date -v-5d +%F 2>/dev/null || date -d '5 days ago' +%F)
integer edits=0
todo() {  # the date of the item above the code-review item (each call a change to the file)
  edits+=1
  print -r -- "## 1. Land what's in flight

### [~] A bug

Last checked: $1, abc1234: present (check $edits).

### [ ] The code reviews of last week

## 2. Later" > TODO.md
}
setup() {  # a fresh origin and clone at $tmp/$1, with or without a TODO.md
  git init -q --bare $tmp/$1.git
  git clone -q $tmp/$1.git $tmp/$1 2>/dev/null
  cd $tmp/$1
  git config user.name t; git config user.email t@t; git config core.hooksPath $here
  [[ $2 == todo ]] && todo $today
  print one > a.txt; git add -A; git commit -qm one; git push -q origin HEAD:main 2>/dev/null
  git branch -q -u origin/main
}
push() { out=$(env $@ git push -q origin HEAD:main 2>&1); rc=$? }

setup game todo
print two >> a.txt; todo $today; git commit -qam two; push
check "a push changing TODO.md, every item current, passes" pass "$out" $rc
print three >> a.txt; git commit -qam three; push
check "a push not changing TODO.md is refused" refused "$out" $rc
[[ $out == *"changes TODO.md"* ]] || { print "FAIL  ... saying why: $out"; failed+=1 }
push TODO_CHECKED=1
check "TODO_CHECKED=1 lets it through" pass "$out" $rc
todo $old; git commit -qam stale; push
check "an item last checked 5 days ago is refused" refused "$out" $rc
[[ $out == *"A bug: last checked $old"* ]] || { print "FAIL  ... naming the item: $out"; failed+=1 }
todo $today; git commit -qam fresh; push
check "rechecked, it passes" pass "$out" $rc

print "path = \"~/Library/CloudStorage/$pd-someone@example.org-folder/x\"" > b.txt; git add b.txt
todo $today; git commit -qm leak
print "path = \"~/Library/CloudStorage/$pd-*-folder/x\"" > b.txt; git commit -qam "found by pattern"; push
check "a cloud folder's full name, taken out again in the same push, is refused" refused "$out" $rc
[[ $out == *"$pd-someone"* ]] || { print "FAIL  ... showing the line: $out"; failed+=1 }
push PRIVATE_CHECKED=1
check "PRIVATE_CHECKED=1 lets it through" pass "$out" $rc
# (from here to the add-on's, TODO_CHECKED=1: only the private-details check is left to refuse)
print 'secret@example\.org' > .git/info/private_patterns
print 'mail = "Secret@Example.org"' > c.txt; git add c.txt; git commit -qm mail; push TODO_CHECKED=1
check "a pattern of .git/info/private_patterns, case ignored, is refused" refused "$out" $rc
git reset -q --hard HEAD~1
key=AIza${(l:35::x:)}
print "key = \"$key\"" > c.txt; git add c.txt; git commit -qm key; push TODO_CHECKED=1
check "a Google API key is refused" refused "$out" $rc
git reset -q --hard HEAD~1

# Where else a push can carry one: a message, a merge commit's own lines, the commits a forced push puts in
shows() { [[ $out == *"$1"* ]] || { print "FAIL  ... showing the line: $out"; failed+=1 } }
print two > c.txt; git add c.txt; git commit -qm "found it" -m "the key is $key"; push TODO_CHECKED=1
check "a private detail in a commit's message is refused" refused "$out" $rc
shows "message: the key is $key"
git reset -q --hard HEAD~1
tag() { git tag -a $1 -m $2; out=$(git push -q origin $1 2>&1); rc=$? }
tag v1 "the first"; check "a clean tag passes" pass "$out" $rc
tag v2 "the key is $key"; check "a private detail in a tag's message is refused" refused "$out" $rc
shows "message: the key is $key"
merge() {  # the right branch's line in the merge of two branches, which neither has
  git checkout -q -B left origin/main; print left > left.txt; git add left.txt; git commit -qm left
  git checkout -q -B right origin/main; print right > right.txt; git add right.txt; git commit -qm right
  git merge -q --no-ff --no-commit left > /dev/null 2>&1
  print -r -- $1 > right.txt; git add right.txt; git commit -qm merged
  push TODO_CHECKED=1
}
merge "k = $key"; check "a private detail written in a merge commit itself is refused" refused "$out" $rc
shows "right.txt: k = $key"
merge "+ $key"
check "... on a line starting with a plus, shown in a merge's diff as a file's name is" refused "$out" $rc
shows "right.txt: + $key"
merge "mended"; check "a clean merge passes" pass "$out" $rc
git checkout -q -B known origin/main; print -l {1..9} > both.txt; git add both.txt; git commit -qm nine
print "k = $key" >> both.txt; git commit -qam known; push TODO_CHECKED=1 PRIVATE_CHECKED=1
git checkout -q -B late HEAD~1; print -l late {1..9} > both.txt; git commit -qam late
git merge -q --no-ff -m merged origin/main > /dev/null; push TODO_CHECKED=1
check "a merge isn't refused for a line the remote's branch has already, in a file both changed" pass "$out" $rc
unfetched() {  # another clone moves the branch `shared` on, unfetched here; then this clone's push is forced over it
  rm -rf $tmp/other; git clone -q $tmp/game.git $tmp/other 2>/dev/null
  (cd $tmp/other; git config user.name t; git config user.email t@t; print $RANDOM$RANDOM > other.txt
    git add other.txt; git commit -qm other; git push -q -f origin HEAD:refs/heads/shared 2>/dev/null)
  out=$(git push -q --force origin HEAD:refs/heads/shared 2>&1); rc=$?
}
git checkout -q -B mine origin/main; print mine > mine.txt; git add mine.txt; git commit -qm mine; unfetched
check "a clean push forced over a commit this clone hasn't fetched passes" pass "$out" $rc
print "k = $key" > mine.txt; git commit -qam leak; unfetched
check "a private detail in a push forced over a commit this clone hasn't fetched is refused" refused "$out" $rc
shows "mine.txt: k = $key"
git checkout -q -B broken origin/main; print broken > broken.txt; git add broken.txt; git commit -qm broken
blob=$(git rev-parse HEAD:broken.txt); rm -f .git/objects/${blob[1,2]}/${blob[3,-1]}
out=$(print "refs/heads/broken $(git rev-parse HEAD) refs/heads/broken ${(l:40::0:)}" | $here/pre-push origin o 2>&1)
rc=$?; check "commits git can't read are refused, not taken for clean" refused "$out" $rc

setup addon
print 'two' >> a.txt; git commit -qam two; push
check "a repo without TODO.md: a clean push passes" pass "$out" $rc
print "p = \"$pd-someone@example.org-folder\"" >> a.txt; git commit -qam leak; push
check "a repo without TODO.md: a private detail is refused" refused "$out" $rc

# pre-commit: the Rust format, on a workspace of its own (edition 2024, its crates' rustfmt.toml 120 wide)
setup rust
print -r -- $'[workspace]\nmembers = []\n\n[workspace.package]\nedition = "2024"' > Cargo.toml
mkdir -p crates/c/src; print 'max_width = 120' > crates/rustfmt.toml
commit() { out=$(env $@ git commit -qm c 2>&1); rc=$? }
tidy=$'pub fn g() -> u64 {\n    1\n}'
messy='pub fn g()->u64{1}'
# (110 wide: formatted at the crates' 120, wrapped at rustfmt's default 100)
wide=$'pub fn f(alpha_alpha_alpha: u64, beta_beta_beta: u64, gamma_gamma_gamma: u64, delta_delta_delta: u64) -> u64 {\n'
wide+=$'    alpha_alpha_alpha + beta_beta_beta + gamma_gamma_gamma + delta_delta_delta\n}'
print -r -- $tidy > crates/c/src/a.rs; git add -A; commit
check "a commit of formatted Rust passes" pass "$out" $rc
print -r -- $messy > crates/c/src/b.rs; git add -A; commit
check "a commit of unformatted Rust is refused" refused "$out" $rc
[[ $out == *crates/c/src/b.rs* ]] || { print "FAIL  ... naming the file: $out"; failed+=1 }
print -r -- $tidy > crates/c/src/b.rs; git add -A; commit
check "formatted, it passes" pass "$out" $rc
print -r -- $messy > crates/c/src/a.rs; print -r -- $tidy > crates/c/src/c.rs; git add crates/c/src/c.rs; commit
check "unformatted Rust in the working tree, not staged, doesn't block a commit" pass "$out" $rc
print -r -- $messy > crates/c/src/d.rs; git add crates/c/src/d.rs; print -r -- $tidy > crates/c/src/d.rs; commit
check "the staged copy counts, not the working tree's" refused "$out" $rc
git add crates/c/src/d.rs; commit
check "... staged again formatted, it passes" pass "$out" $rc
print -r -- $wide > crates/c/src/e.rs; git add crates/c/src/e.rs; commit
check "the crates' own rustfmt.toml is read (a 110-wide line, under its 120)" pass "$out" $rc
print 'pub fn h({' > crates/c/src/f.rs; git add crates/c/src/f.rs; commit
check "staged Rust that doesn't parse is refused" refused "$out" $rc
git reset -q crates/c/src/f.rs; git checkout -q -- crates/c/src/a.rs 2>/dev/null
setup addon2
print -r -- $messy > x.rs; git add x.rs; commit
check "a repo without a Cargo.toml (the add-on's) isn't checked" pass "$out" $rc

(( failed )) && { print "$failed failed"; exit 1 }
print "all passed"
