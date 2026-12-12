#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# what this section needs that the old one-file run.sh had done before it
cd "$T"
snap() { (cd "$1" && find . -type f -exec cksum {} + | LC_ALL=C sort -k3); }
# ---------- signed approvals (root uses only versions signed on the Mac) ----------
SA="$T/signed"; mkdir -p "$SA"
ssh-keygen -q -t ed25519 -N '' -C approver -f "$SA/key"
printf 'jay namespaces="agentkit" %s\n' "$(cat "$SA/key.pub")" > "$SA/allowed_signers"
ssh-keygen -q -t ed25519 -N '' -C mallory -f "$SA/badkey"
mkdir -p "$SA/work/srcA/rules"; echo "Approved rule v1." > "$SA/work/srcA/rules/ar.md"; printf 'name: srcA\nrequired:\n  rules: [ar]\n' > "$SA/work/srcA/kit.yaml"
( cd "$SA/work/srcA" && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm v1 && git clone -q --bare . "$SA/srcA.git" && git remote add origin "$SA/srcA.git" && git fetch -q origin )
mkdir -p "$SA/appr-work"; ( cd "$SA/appr-work" && git init -q && git config user.name t && git config user.email t@t && git commit -q --allow-empty -m start && git clone -q --bare . "$SA/approvals.git" && git remote add origin "$SA/approvals.git" )
out=$(kit approve "$SA/appr-work" "$SA/work/srcA" --key "$SA/key" --yes 2>&1); rc=$?
check "approve signs and commits" '[ $rc -eq 0 ] && [ -f "$SA/appr-work/approved.txt.sig" ] && grep -q "^serial: 1$" "$SA/appr-work/approved.txt" && grep -q "^srcA " "$SA/appr-work/approved.txt"'
git -C "$SA/appr-work" push -q origin HEAD:master 2>/dev/null || git -C "$SA/appr-work" push -q origin HEAD 2>/dev/null
RH="$T/roothome"; mkdir -p "$RH"
rk() { HOME="$RH" AGENTKIT_CONFIG="$RH/.config/agentkit" AGENTKIT_SOURCES="$RH/agentkit" "$KIT" "$@"; }
out=$(rk init "file://$SA/srcA.git" --approvals "file://$SA/approvals.git" --signers "$SA/allowed_signers" 2>&1); rc=$?
v1=$(git -C "$SA/work/srcA" rev-parse HEAD)
check "signed init uses the approved commit" '[ $rc -eq 0 ] && [ "$(git -C "$RH/agentkit/srcA" rev-parse HEAD)" = "$v1" ] && grep -q "ar.md" "$RH/.claude/CLAUDE.md"'
check "machine.yaml keeps approvals and signers" 'grep -q "^approvals: file://" "$RH/.config/agentkit/machine.yaml" && grep -q "^signers: " "$RH/.config/agentkit/machine.yaml"'
( cd "$SA/work/srcA" && echo "Unapproved v2." > rules/ar.md && git commit -qam v2 && git push -q origin HEAD 2>/dev/null )
out=$(rk sync 2>&1)
check "unapproved new commit is not used" '[ "$(git -C "$RH/agentkit/srcA" rev-parse HEAD)" = "$v1" ] && grep -q "v1" "$RH/agentkit/srcA/rules/ar.md"'
rk add skill nothing >/dev/null 2>&1
M="$RH/.config/agentkit/machine.yaml"; cp "$M" "$T/m.ok"; er=0
for x in '' ' [oops'; do   # an approvals line written wrong: kit add (rm: the same check) does not write machine.yaml without it, kit sync stops
    sed "s#^approvals: .*#approvals:$x#" "$T/m.ok" > "$M"; cp "$M" "$T/m.bad"
    for a in 'add rule ar' sync; do out=$(rk $a 2>&1); c=$?; [ $c = 1 ] && grep -q "approvals 讀不出值" <<< "$out" && cmp -s "$M" "$T/m.bad" || { er=$((er + 1)); echo "  kit $a (approvals:$x): $c $out"; }; done
done; cp "$T/m.ok" "$M"
check "an approvals line written wrong: kit add and sync stop, machine.yaml as it was" '[ $er = 0 ]'
check "add/rm keep the approvals setting" 'grep -q "^approvals: " "$RH/.config/agentkit/machine.yaml"'
out=$(kit approve "$SA/appr-work" "$SA/work/srcA" --key "$SA/key" --yes 2>&1)
check "approve shows what changed" 'echo "$out" | grep -q "v2" && echo "$out" | grep -q "rules/ar.md"'
cp "$SA/appr-work/approved.txt" "$SA/appr1.txt.v2"; git -C "$SA/appr-work" show HEAD~1:approved.txt > "$SA/old.txt"; git -C "$SA/appr-work" show HEAD~1:approved.txt.sig > "$SA/old.sig"
git -C "$SA/appr-work" push -q origin HEAD 2>/dev/null
out=$(rk sync 2>&1)
check "approved v2 is used after approve" '[ "$(git -C "$RH/agentkit/srcA" rev-parse HEAD)" = "$(git -C "$SA/work/srcA" rev-parse HEAD)" ] && echo "$out" | grep -q 換到核准的版本'
# someone with write access to the approvals repo but without the key
( cd "$SA/appr-work" && printf '# x\nserial: 9\nsrcA %s\n' "$v1" > approved.txt && git commit -qam forged && git push -q origin HEAD 2>/dev/null )
out=$(rk sync 2>&1)
check "edited list without a new signature is refused" 'echo "$out" | grep -q 簽章不對 && grep -q "Unapproved v2" "$RH/agentkit/srcA/rules/ar.md"'
( cd "$SA/appr-work" && rm -f approved.txt.sig && ssh-keygen -Y sign -q -f "$SA/badkey" -n agentkit approved.txt && git add -A && git commit -qm forged2 && git push -q origin HEAD 2>/dev/null )
out=$(rk sync 2>&1)
check "list signed by another key is refused" 'echo "$out" | grep -q 簽章不對 && grep -q "Unapproved v2" "$RH/agentkit/srcA/rules/ar.md"'
( cd "$SA/appr-work" && cp "$SA/old.txt" approved.txt && cp "$SA/old.sig" approved.txt.sig && git add -A && git commit -qm replay && git push -q origin HEAD 2>/dev/null )
out=$(rk sync 2>&1)
check "an older signed list (serial 1) cannot roll back" 'echo "$out" | grep -q "比上次用的舊" && grep -q "Unapproved v2" "$RH/agentkit/srcA/rules/ar.md"'
echo "local edit" >> "$RH/agentkit/srcA/rules/ar.md"
( cd "$SA/appr-work" && git checkout -q HEAD~3 -- approved.txt approved.txt.sig && git commit -qm restore && git push -q origin HEAD 2>/dev/null )
out=$(rk sync 2>&1)
check "local edits in the clone are reset to the approved commit" '! grep -q "local edit" "$RH/agentkit/srcA/rules/ar.md"'
# status --json with approvals: only the approvals clone that is here already (never pulled), nothing written
v2=$(git -C "$SA/work/srcA" rev-parse HEAD)
kit approve "$SA/appr-work" "$SA/work/srcA" --key "$SA/key" --yes >/dev/null 2>&1; git -C "$SA/appr-work" push -q origin HEAD 2>/dev/null   # serial 3, not pulled here
snap "$RH" > "$T/rst.snap"
out=$(rk status --json 2>/dev/null); rc=$?
check "status --json with approvals: serial, used, valid; the approved commit next to the one in use" '[ $rc -eq 0 ] && echo "$out" | grep -qxF "  \"approvals\": {\"serial\": 2, \"used\": 2, \"valid\": true}," &&
    echo "$out" | grep -qxF "    {\"name\": \"srcA\", \"source\": \"file://$SA/srcA.git\", \"dir\": \"$RH/agentkit/srcA\", \"commit\": \"$v2\", \"approved\": \"$v2\"}"'
check "status --json with approvals: nothing fetched or written" 'snap "$RH" | cmp -s - "$T/rst.snap"'
check "status --json with approvals: nothing waits for the signer (the remote is at the approved commit)" 'echo "$out" | grep -qxF "  \"pending\": [],"'
echo "srcB 0123456789012345678901234567890123456789" >> "$RH/agentkit/.approvals/approved.txt"
out=$(rk status --json 2>/dev/null); rc=$?
check "status --json: an edited approved.txt is not valid, no approved commits" '[ $rc -eq 0 ] && echo "$out" | grep -qxF "  \"approvals\": {\"serial\": 2, \"used\": 2, \"valid\": false}," &&
    echo "$out" | grep -qxF "    {\"name\": \"srcA\", \"source\": \"file://$SA/srcA.git\", \"dir\": \"$RH/agentkit/srcA\", \"commit\": \"$v2\", \"approved\": null}"'
git -C "$RH/agentkit/.approvals" checkout -q -- approved.txt
NC="$T/noclone"; mkdir -p "$NC/conf"; cp "$RH/.config/agentkit/machine.yaml" "$NC/conf/"
out=$(HOME="$RH" AGENTKIT_CONFIG="$NC/conf" AGENTKIT_SOURCES="$NC/src" "$KIT" status --json 2>/dev/null); rc=$?
check "status --json: no approvals clone yet: not valid, none made" '[ $rc -eq 0 ] && echo "$out" | grep -qxF "  \"approvals\": {\"serial\": null, \"used\": null, \"valid\": false}," &&
    echo "$out" | grep -qxF "    {\"name\": \"srcA\", \"source\": \"file://$SA/srcA.git\", \"dir\": \"$NC/src/srcA\", \"commit\": null, \"approved\": null}" && [ ! -e "$NC/src" ] && [ "$(ls "$NC/conf")" = machine.yaml ]'
if [ -n "$PWSH" ]; then
    rk status --json 2>/dev/null | grep -v '"at":' > "$T/bst"
    HOME="$RH" AGENTKIT_CONFIG="$RH/.config/agentkit" AGENTKIT_SOURCES="$RH/agentkit" kps status --json 2>/dev/null | tr -d '\r' | grep -v '"at":' > "$T/pst"; rc=${PIPESTATUS[0]}
    check "status --json with approvals: kit.ps1 says the same as unix/kit (serial, used, valid, approved)" '[ $rc -eq 0 ] && grep -qxF "  \"approvals\": {\"serial\": 2, \"used\": 2, \"valid\": true}," "$T/pst" && diff "$T/bst" "$T/pst"'
fi
# a new commit on the source, fetched by kit sync but not approved: kit status says it waits for the signer
( cd "$SA/work/srcA" && echo "v3, not approved yet." > rules/ar.md && git commit -qam v3 && git push -q origin HEAD 2>/dev/null )
rk sync >/dev/null 2>&1; v3=$(git -C "$SA/work/srcA" rev-parse HEAD)
out=$(rk status --json 2>/dev/null); rc=$?
check "status --json: a new commit kit sync fetched but nobody approved waits for the signer (pending, kind sign)" '[ $rc -eq 0 ] && [ "$(git -C "$RH/agentkit/srcA" rev-parse HEAD)" = "$v2" ] &&
    printf "%s" "$out" | python3 -c "import json,sys;p=json.load(sys.stdin)[\"pending\"];assert len(p)==1 and p[0][\"kind\"]==\"sign\" and p[0][\"name\"]==\"srcA\" and p[0][\"commits\"]==1 and p[0][\"head\"]==sys.argv[1] and p[0][\"what\"]==\"srcA 有 1 個新 commit 等核准\" and p[0][\"since\"]>1e12 and p[0][\"machine\"]" "$v3"'
kit approve "$SA/appr-work" "$SA/work/srcA" --key "$SA/key" --yes >/dev/null 2>&1; git -C "$SA/appr-work" push -q origin HEAD 2>/dev/null; rk sync >/dev/null 2>&1
out=$(rk status --json 2>/dev/null)
check "status --json: approved and synced: nothing pending" 'echo "$out" | grep -qxF "  \"pending\": []," && [ "$(git -C "$RH/agentkit/srcA" rev-parse HEAD)" = "$v3" ]'
out=$(HOME="$RH" AGENTKIT_CONFIG="$RH/.config/agentkit" AGENTKIT_SOURCES="$RH/agentkit2" "$KIT" init "file://$SA/srcA.git" --approvals "$SA/nowhere" --signers "$SA/allowed_signers" 2>&1); rc=$?
check "signed init without a valid list stops" '[ $rc -ne 0 ] && [ ! -e "$RH/agentkit2/srcA/rules" ]'
# the approvals repo and key are remembered: kit approve <clone> --push; kit list --json says what this computer signs
( cd "$SA/work/srcA" && echo "v4." > rules/ar.md && git commit -qam v4 && git push -q origin HEAD 2>/dev/null )
out=$(kit approve "$SA/work/srcA" --yes --push 2>&1); rc=$?
check "approve <clone>: the approvals repo and key of last time; --push pushes it" '[ $rc -eq 0 ] && echo "$out" | grep -q 推上去了 &&
    [ "$(git -C "$SA/approvals.git" show HEAD:approved.txt | awk "\$1 == \"srcA\" { print \$2 }")" = "$(git -C "$SA/work/srcA" rev-parse HEAD)" ]'
out=$(kit approve 2>&1); rc=$?
check "approve with no clone: usage" '[ $rc -ne 0 ] && echo "$out" | grep -q 用法'
SC="$T/signconf"; mkdir -p "$SC"; cp "$HOME/.config/agentkit/state.tsv" "$SC/"   # (this HOME has no kit init: its own config, the same state)
AGENTKIT_CONFIG="$SC" AGENTKIT_SOURCES="$T/signsrc" kit init "$SA/work/srcA" >/dev/null 2>&1
out=$(AGENTKIT_CONFIG="$SC" AGENTKIT_SOURCES="$T/signsrc" kit list --json 2>/dev/null)
check "list --json: sign, the approvals this computer signs with" 'printf "%s" "$out" | python3 -c "import json,sys;s=json.load(sys.stdin)[\"sign\"];assert s[\"approvals\"].endswith(\"/appr-work\") and s[\"serial\"]>=4 and s[\"approved\"]==[{\"name\":\"srcA\",\"commit\":\"$(git -C "$SA/work/srcA" rev-parse HEAD)\"}], s"'
# kit-rs with approvals (#291, t1h ①): kit self-update places kit-rs only when its sha256 is the one the signed record names
# together with kit's commit (kit-rs <commit>, kit-rs-<os>-<cpu> <sha256>: lines put in approved.txt before kit approve, as
# kit-autosign does); the SHA256SUMS next to it in ~/src/kit-rs.git is not trusted
case $(uname -s)-$(uname -m) in Linux-x86_64) RP=linux-x86_64;; Darwin-arm64) RP=darwin-aarch64;; *) RP=;; esac
if [ -n "$RP" ]; then
    s256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d' ' -f1; }
    KS="$SA/work/agentkit"; KB="$T/kitrs"; KL="$RH/.local/share/agentkit"; mkdir -p "$KS" "$KB"
    cp -R "$HERE/../unix" "$HERE/../templates" "$HERE/../tools" "$HERE/../VERSION" "$KS/"
    ( cd "$KS" && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm k1 && git clone -q --bare . "$SA/agentkit.git" )
    kc=$(git -C "$KS" rev-parse HEAD)
    krs() { # krs [EXTRA] : root's ~/src/kit-rs.git's kit-rs: kc, a kit-rs-<this machine> that says kc (EXTRA: a line more), SHA256SUMS that agrees
        echo "$kc" > "$KB/COMMIT"; printf '#!/bin/sh\necho %s\n%s' "$kc" "${1:-}" > "$KB/kit-rs-$RP"; chmod 755 "$KB/kit-rs-$RP"
        printf '%s  kit-rs-%s\n' "$(s256 "$KB/kit-rs-$RP")" "$RP" > "$KB/SHA256SUMS"
        ( cd "$KB" && { [ -d .git ] || git init -q; } && git add -A && git -c user.name=t -c user.email=t@t commit -qm kit-rs && git push -q -f "${KT:-$RH/src/kit-rs.git}" HEAD:refs/heads/kit-rs )
    }
    git init -q --bare "$RH/src/kit-rs.git"; krs; ks=$(s256 "$KB/kit-rs-$RP")
    git clone -q "file://$SA/agentkit.git" "$RH/src/agentkit"; HOME="$RH" sh "$RH/src/agentkit/unix/install.sh" --quiet >/dev/null 2>&1
    ( cd "$SA/appr-work" && { awk '$1 !~ /^kit-rs/' approved.txt; printf 'kit-rs %s\nkit-rs-%s %s\n' "$kc" "$RP" "$ks"; } > a.new && mv a.new approved.txt )
    kit approve "$SA/appr-work" "$KS" --key "$SA/key" --yes >/dev/null 2>&1; git -C "$SA/appr-work" push -q origin HEAD 2>/dev/null
    printf '#!/bin/sh\n[ "$1" = --commit ] && exec cat "%s/.rev"\nexec "%s" "$@"\n' "$KL" "$KIT_RS" > "$T/kit-rs-any"; chmod +x "$T/kit-rs-any"   # (the kit-rs built here, of the commit installed)
    rk2() { HOME="$RH" KIT_RS="$T/kit-rs-any" AGENTKIT_CONFIG="$RH/.config/agentkit" AGENTKIT_SOURCES="$RH/agentkit" "$KL/kit" "$@"; }
    out=$(rk2 self-update 2>&1)
    check "approvals: self-update places kit-rs whose sha256 the signed record names with kit's commit" '[ "$("$KL/kit-rs" --commit)" = "$kc" ] && echo "$out" | grep -qF "kit-rs 放好了（kit-rs-$RP，sha256 對過核准紀錄）" && grep -qxF "kit-rs-$RP $ks" "$SA/appr-work/approved.txt"'
    rm -f "$KL/kit-rs"; krs "# not what was signed"; out=$(rk2 self-update 2>&1)
    check "approvals: a kit-rs changed after signing (its SHA256SUMS changed with it) is refused: the record's sha256 counts" '[ ! -e "$KL/kit-rs" ] && echo "$out" | grep -qF "跟核准紀錄的 ${ks:0:12} 不一樣"'
    # install.sh run by hand (a kit-rs that broke): the same, the signed record decides, not SHA256SUMS
    ri() { HOME="$RH" AGENTKIT_CONFIG="$RH/.config/agentkit" AGENTKIT_SOURCES="$RH/agentkit" sh "$RH/src/agentkit/unix/install.sh" 2>&1; }
    out=$(ri); r=$?
    check "approvals: install.sh refuses a kit-rs that is not the signed one" '[ $r = 1 ] && [ ! -e "$KL/kit-rs" ] && echo "$out" | grep -qF "的 sha256 跟簽過的核准紀錄的不一樣，不放。停在這裡"'
    krs; out=$(ri); r=$?
    check "approvals: install.sh places the signed one" '[ $r = 0 ] && [ "$("$KL/kit-rs" --commit)" = "$kc" ] && echo "$out" | grep -qF "kit-rs 也放好了（sha256 對過簽過的核准紀錄）"'
    rm -f "$KL/kit-rs"; AF="$RH/agentkit/.approvals/approved.txt"; [ -f "$AF" ] || AF="$(sed -n 's/^approvals: *//p' "$RH/.config/agentkit/machine.yaml")/approved.txt"
    cp "$AF" "$T/af"; echo "# changed" >> "$AF"; out=$(ri); r1=$?; cp "$T/af" "$AF"
    cp "$RH/.config/agentkit/state.tsv" "$T/st"; awk -F'\t' -v OFS='\t' '$1 == "approvals" && $2 == "serial" { $3 = 999 } { print }' "$T/st" > "$RH/.config/agentkit/state.tsv"; ri >/dev/null; r2=$?; cp "$T/st" "$RH/.config/agentkit/state.tsv"
    cp "$RH/.config/agentkit/machine.yaml" "$T/my"; sed 's/^approvals:.*/approvals:/' "$T/my" > "$RH/.config/agentkit/machine.yaml"; out3=$(ri); r3=$?; cp "$T/my" "$RH/.config/agentkit/machine.yaml"
    check "approvals: install.sh places none with a record changed after signing, one older than the last used, an approvals line with no value" '[ $r1 = 1 ] && [ $r2 = 1 ] && [ $r3 = 1 ] && [ ! -e "$KL/kit-rs" ] && echo "$out" | grep -qF "簽過的核准紀錄沒有這一版" && echo "$out3" | grep -qF "approvals 讀不出值"'
    krs "# not what was signed"   # (its SHA256SUMS agrees: placed only if approvals were taken as none)
    my="$RH/.config/agentkit/machine.yaml"; av=$(sed -n 's/^approvals: *//p' "$T/my"); sg=$(sed -n 's/^signers: *//p' "$T/my"); bad=""
    for w in bom space indent quote; do
        case $w in bom) { printf '\357\273\277approvals: %s\n' "$av"; echo "signers: $sg"; };; space) printf 'approvals : %s\nsigners: %s\n' "$av" "$sg";;
            indent) printf '  approvals: %s\n  signers: %s\n' "$av" "$sg";; quote) printf '"approvals": %s\nsigners: %s\n' "$av" "$sg";; esac > "$my"
        ri >/dev/null && bad="$bad $w"; [ ! -e "$KL/kit-rs" ] || { bad="$bad $w:placed"; rm -f "$KL/kit-rs"; }
    done; cp "$T/my" "$my"
    check "approvals: install.sh, the key written another way (a UTF-8 BOM, a space before the colon, indented, quoted): not taken as none:${bad:- ok}" '[ -z "$bad" ]'
    # root's ~/src/kit-rs.git, a clone of CI's (jay's): its kit-rs branch fetched from origin first, so it is not stuck at the
    # version it was cloned at (12/12: root's kit had no kit-rs, every hook of home/t2 failed)
    git init -q --bare "$T/ci-kitrs.git"; git -C "$RH/src/kit-rs.git" remote add origin "$T/ci-kitrs.git"; KT="$T/ci-kitrs.git" krs
    out=$(rk2 self-update 2>&1)
    check "approvals: ~/src/kit-rs.git a clone behind its origin: its kit-rs fetched first, then placed" '[ "$("$KL/kit-rs" --commit)" = "$kc" ] && echo "$out" | grep -qF "kit-rs 放好了（kit-rs-$RP，sha256 對過核准紀錄）"'
fi

finish
