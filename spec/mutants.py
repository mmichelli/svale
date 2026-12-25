#!/usr/bin/env python3
"""Break the specifications on purpose and see that each break is caught.

    spec/mutants.py /path/to/tla2tools.jar

A promise no break can violate is checking nothing.  Each entry names the
break, the text it replaces (exactly once) and the promises that may catch it.
"""
import os, re, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
M = [
 # module, config, what is broken, old, new, caught by
 ("Meeting","Meeting","the window says closed before the media helper has answered",
  'want\' = s /\\ shown\' = "changing"', "want' = s /\\ shown' = s", "ShownIsTrue ClosedStaysInTheRoom"),
 ("Meeting","Meeting","an answer to an older command counts",
  "IF Head(acks) = n THEN want", "IF TRUE THEN want", "ShownIsTrue ClosedStaysInTheRoom"),
 ("Meeting","Meeting","the media helper takes a closed session for being on air",
  '[] s = "Recess" -> "slate" [] OTHER', '[] s = "Recess" -> "slate" [] s = "Closed" -> "live" [] OTHER', "ClosedStaysInTheRoom"),
 ("Meeting","Meeting","an outside system can end a recess onto the air",
  's \\in {"Recess", "Ended"} /\\ May(want, s)\n            /\\ Tell(s)', 'TRUE\n            /\\ Tell("Active")', "OnAirOnlyByTheClerk"),
 ("Meeting","Meeting","a computer that lost power goes back on air by itself",
  'want\' = IF want = "Active" THEN "Recess" ELSE want', "want' = want", "OnAirOnlyByTheClerk"),
 ("Meeting","Meeting","the recording goes on into the closed session",
  'IF ~Records(c.mode) /\\ IsOpen THEN Shut("closed") ELSE files', "files", "OneFileAtATime"),
 ("Meeting","Meeting","a crash leaves the file open",
  'files\' = IF IsOpen THEN Shut("cut") ELSE files', "files' = files", "OneFileAtATime"),
 ("Meeting","Meeting","a file is cleared before the server has it",
  "/\\ files[i].there /\\ ~files[i].gone", '/\\ files[i].is # "open" /\\ ~files[i].gone', "NothingLostUnsent"),
 ("Meeting","Meeting","a file is sent while it is being written",
  'net /\\ files[i].is \\in {"closed", "cut"} /\\', "net /\\", "NoHalfFileSent"),
 ("Meeting","Meeting","the engine writes words nobody said",
  "/\\ answered < spoken /\\ answered' = answered + 1", "/\\ answered < 2 /\\ answered' = answered + 1", "NoWordsFromNothing"),
 ("Meeting","MeetingLive","nobody asks again after a crash",
  '/\\ ~up /\\ up\' = TRUE /\\ mode\' = "shut"\n  /\\ Tell(want)', '/\\ ~up /\\ up\' = TRUE /\\ mode\' = "shut"\n  /\\ UNCHANGED <<want, shown, n, cmds>>', "Settles"),
 ("Meeting","MeetingLive","a file that was cut is never sent",
  'net /\\ files[i].is \\in {"closed", "cut"} /\\', 'net /\\ files[i].is = "closed" /\\', "AllSent"),
 ("Meeting","MeetingLive","speech an engine died with is forgotten",
  "/\\ WF_vars(AnyAnswer)", "", "AllAnswered"),
 ("Archive","Archive","the master is made before all the files are in",
  "here = Files /\\ master = {}", "here # {} /\\ master = {}", "WholeMaster"),
 ("Archive","Archive","a new draft goes out on an old yes",
  "(asksYes => approved = draft)", "(asksYes => approved > 0)", "ApprovedIsWhatIsOut PublishStep"),
 ("Archive","Archive","nobody is asked",
  "/\\ (asksYes => approved = draft)", "", "ApprovedIsWhatIsOut PublishStep"),
 ("Archive","Archive","a withdrawn meeting is served when the master is late",
  "served' = ~withdrawn", "served' = TRUE", "WithdrawnIsGone"),
 ("Archive","Archive","a message is given up when the server falls",
  "/\\ SF_vars(Deliver)", "", "AllTold"),
]
def main(jar):
    missed = 0
    for module, cfg, what, old, new, by in M:
        src = open(f"{HERE}/{module}.tla", encoding="utf-8").read()
        if src.count(old) != 1:
            print(f"STALE   {what}: its text is there {src.count(old)} times"); missed += 1; continue
        with tempfile.TemporaryDirectory() as d:
            open(f"{d}/{module}.tla", "w").write(src.replace(old, new))
            open(f"{d}/{cfg}.cfg", "w").write(open(f"{HERE}/{cfg}.cfg").read())
            r = subprocess.run(["java", "-Xmx6g", "-XX:+UseParallelGC", "-cp", jar, "tlc2.TLC", "-noGenerateSpecTE", "-workers", "auto", "-config", f"{cfg}.cfg", module], cwd=d, capture_output=True, text=True)
        hit = re.search(r"(?:Invariant|(?:Temporal|Action) property) (\w+) (?:is|was) violated", r.stdout)
        name = hit.group(1) if hit else None
        if name in by.split(): print(f"caught  {what}  ({name})")
        else:
            missed += 1; print(f"MISSED  {what}  (got {name}, exit {r.returncode})")
            if not hit and r.returncode: print("        " + "\n        ".join(l for l in r.stdout.splitlines() if "rror" in l or "line" in l)[:500])
    sys.exit(1 if missed else 0)
if __name__ == "__main__": main(os.path.abspath(sys.argv[1]))
