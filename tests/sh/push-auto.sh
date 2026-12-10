#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- push: progress (kit push --status), sending leftovers (kit push --auto), from the Stop hook (#252) ----------
D="$T/pushauto"; DW="$D/work"; R1="$D/one.git"; PST="$HOME/.config/agentkit/push"
git -c init.defaultBranch=main init -q --bare "$R1"; git -c init.defaultBranch=main init -q "$DW"
printf 'name: work\npush: direct\n' > "$DW/kit.yaml"; mkdir -p "$DW/rules"; echo "Mine." > "$DW/rules/mine.md"
git -C "$DW" config user.name tester; git -C "$DW" config user.email me@home.example
git -C "$DW" add -A; git -C "$DW" commit -qm init; git -C "$DW" remote add one "$R1"; git -C "$DW" push -q one main 2>/dev/null; git -C "$DW" fetch -q one
cd "$T"; kit init "$DW" >/dev/null 2>&1
out=$(kit push --status --json 2>/dev/null); rc=$?
check "push --status: nothing sent yet: an empty list" '[ $rc -eq 0 ] && [ "$out" = "{\"pushes\": []}" ]'
# what --status makes of a push that runs, one quiet for a minute, one whose kit is gone, one done
now=$(date +%s); sleep 0 & dead=$!; wait $dead
mkdir -p "$PST"
st() { printf '{"source": "%s", "dry_run": false, "step": 2, "of": 5, "text": "跑 kit check", "started": %s000, "beat": %s000, "pid": %s, "done": %s, "result": %s}\n' "$1" "$now" "$2" "$3" "$4" "$5" > "$PST/$1.json"; }
st a "$now" $$ false null; st b $((now - 60)) $$ false null; st c "$now" "$dead" false null; st d $((now - 600)) "$dead" true '{"sent": true, "pr_url": null, "error": null}'
out=$(kit push --status --json 2>/dev/null); rc=$?
check "push --status: running, stalled by an old beat, stalled by a gone kit, done" '[ $rc -eq 0 ] && echo "$out" | grep -qF "\"pid\": $$, \"done\": false, \"result\": null, \"stalled\": false}, {\"source\": \"b\"" && echo "$out" | grep -qF "\"source\": \"b\", \"dry_run\": false, \"step\": 2, \"of\": 5, \"text\": \"跑 kit check\", \"started\": ${now}000, \"beat\": $((now - 60))000, \"pid\": $$, \"done\": false, \"result\": null, \"stalled\": true}" && echo "$out" | grep -qF "\"pid\": $dead, \"done\": false, \"result\": null, \"stalled\": true}" && echo "$out" | grep -qF "\"error\": null}, \"stalled\": false}]}"'
out=$(kit push --status --to a --json 2>/dev/null)
check "push --status --to: that source only" '[ "$(echo "$out" | grep -o "\"source\"" | wc -l | tr -d " ")" = 1 ] && echo "$out" | grep -qF "{\"pushes\": [{\"source\": \"a\""'
out=$(kit push --status 2>&1)
check "push --status (for people): a line each, stalled said" 'echo "$out" | grep -qxF "a：2/5 跑 kit check" && echo "$out" | grep -q "^b：2/5 跑 kit check（卡住了"'
rm -f "$PST"/[abcd].json
# a push writes its progress: done, sent, every step
cd "$DW"; echo "Mine, changed." > rules/mine.md
kit push --to work >/dev/null 2>&1
out=$(kit push --status --to work --json 2>/dev/null)
check "push: its progress says done and sent" 'echo "$out" | grep -qF "{\"pushes\": [{\"source\": \"work\", \"dry_run\": false, \"step\": 5, \"of\": 5, \"text\": \"送出了\"" && echo "$out" | grep -qF "\"done\": true, \"result\": {\"sent\": true, \"pr_url\": null, \"error\": null}, \"stalled\": false}]}" && [ "$(git --git-dir="$R1" rev-parse main)" = "$(git rev-parse HEAD)" ]'
# --auto: not a file changed in the last 10 minutes
echo "Mine, young." > rules/mine.md; h=$(git rev-parse HEAD)
out=$(kit push --auto --json 2>/dev/null); rc=$?
check "push --auto: a file changed just now is left (someone may still be editing)" '[ $rc -eq 0 ] && [ "$out" = "{\"throttled\": false, \"sources\": [{\"source\": \"work\", \"result\": \"skipped\", \"why\": \"rules/mine.md 10 分鐘內改過，可能還有人在改\", \"pr_url\": null}]}" ] && [ "$(git rev-parse HEAD)" = "$h" ]'
out=$(kit push --auto --json 2>/dev/null); rc=$?
check "push --auto: at most every 10 minutes" '[ $rc -eq 0 ] && [ "$out" = "{\"throttled\": true, \"sources\": []}" ]'
touch -t 202001010000 rules/mine.md
# waiting for the owner to let a file through (the commit hook's ask): left, nothing approved
kit pending add --no-task t "要你同意：放行 work 的 1 個檔案" --id allow-work >/dev/null 2>&1
out=$(kit push --auto --force --json 2>/dev/null)
check "push --auto: a source waiting for the owner's 放行 is left" 'echo "$out" | grep -qF "\"result\": \"skipped\", \"why\": \"等站長放行檔案（kit pending 的 allow-work）\"" && [ "$(git rev-parse HEAD)" = "$h" ]'
kit pending done allow-work >/dev/null 2>&1
# a commit hook saying no: left as it was, said why
printf '#!/bin/sh\necho "hook: ask the owner" >&2\nexit 1\n' > .git/hooks/pre-commit; chmod +x .git/hooks/pre-commit
out=$(kit push --auto --force --json 2>/dev/null)
check "push --auto: a commit hook refusing: skipped, nothing committed or staged" 'echo "$out" | grep -qF "\"result\": \"skipped\", \"why\": \"commit 失敗" && [ "$(git rev-parse HEAD)" = "$h" ] && [ -z "$(git diff --cached --name-only)" ]'
out=$(kit push --status --to work --json 2>/dev/null)
check "push --status: a push that stopped says why" 'echo "$out" | grep -qF "\"text\": \"沒送出\"" && echo "$out" | grep -qF "\"done\": true, \"result\": {\"sent\": false, \"pr_url\": null, \"error\": \"commit 失敗"'
rm -f .git/hooks/pre-commit
# kit check saying no: left
printf 'TopSecretName\n' > "$HOME/.config/agentkit/private-words.txt"; echo "TopSecretName" > rules/mine.md; touch -t 202001010000 rules/mine.md
out=$(kit push --auto --force --json 2>/dev/null)
check "push --auto: kit check saying no: skipped, said why" 'echo "$out" | grep -qF "\"result\": \"skipped\", \"why\": \"kit check 有問題" && [ "$(git rev-parse HEAD)" = "$h" ]'
rm -f "$HOME/.config/agentkit/private-words.txt"; echo "Mine, old." > rules/mine.md; touch -t 202001010000 rules/mine.md
out=$(kit push --auto --force 2>&1); rc=$?
check "push --auto: an old clean change is sent" '[ $rc -eq 0 ] && echo "$out" | grep -qxF "work：送出了" && [ "$(git --git-dir="$R1" rev-parse main)" = "$(git rev-parse HEAD)" ] && [ "$(git log -1 --format=%s)" = "kit: update rule:mine" ]'
# the Stop hook starts it in the background and never waits for it
printf '#!/bin/sh\nsleep 6\n' > .git/hooks/pre-commit; chmod +x .git/hooks/pre-commit
echo "Mine, from the hook." > rules/mine.md; touch -t 202001010000 rules/mine.md; rm -f "$PST/auto.stamp"
s=$SECONDS; out=$(echo '{}' | KIT_PUSH_AUTO=1 kit task stopcheck --hook 2>&1); rc=$?; e=$((SECONDS - s))
check "stop hook: kit push --auto in the background, not waited for" '[ $rc -eq 0 ] && [ -z "$out" ] && [ $e -le 3 ]'
i=0; while [ $i -lt 40 ] && ! grep -qF "\"text\": \"commit\"" "$PST/work.json" 2>/dev/null; do sleep 0.25; i=$((i + 1)); done
out=$(kit push --status --to work --json 2>/dev/null)
check "push --status: the hook's push, running at commit" 'echo "$out" | grep -qF "\"step\": 4, \"of\": 5, \"text\": \"commit\"" && echo "$out" | grep -qF "\"done\": false, \"result\": null, \"stalled\": false}"'
i=0; while [ $i -lt 60 ] && ! grep -q "^work：" "$PST/auto.log" 2>/dev/null; do sleep 0.5; i=$((i + 1)); done   # (the line after the push is done)
check "stop hook: the push it started is sent, its log says so" 'grep -qF "\"sent\": true" "$PST/work.json" && grep -qxF "work：送出了" "$PST/auto.log" && [ "$(git --git-dir="$R1" rev-parse main)" = "$(git rev-parse HEAD)" ]'
out=$(echo '{}' | KIT_PUSH_AUTO=1 kit task stopcheck --hook 2>&1); rc=$?
check "stop hook: again within 10 minutes: nothing started" '[ $rc -eq 0 ] && [ "$(grep -c "^== " "$PST/auto.log")" = 1 ]'
rm -f .git/hooks/pre-commit
cd "$T"

finish
