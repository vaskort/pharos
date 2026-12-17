# Pharos demo GIF — regenerate with: brew install vhs && vhs demo.tape
# Run from this directory (needs demo-setup.sh, audit-output.txt and trace-output.txt).
# No network, no real npx: a shell function plays back the saved output, which is
# real pharos output from a small demo project. When the CLI's output changes,
# recapture those files in a 120-column terminal and re-record.

Output ../pharos-demo.gif

Set Shell "bash"
Set FontSize 26
Set Width 1840
Set Height 960
Set Theme "Catppuccin Mocha"
Set TypingSpeed 40ms
Set Padding 32

Hide
Type "source ./demo-setup.sh && clear"
Enter
Sleep 500ms
Show

Type "# Which dependencies are vulnerable, and who owns each fix?"
Enter
Sleep 1s

Type "npx pharos-cli audit"
Sleep 500ms
Enter
Sleep 4.5s
Sleep 7s

Type "clear"
Enter
Type "# path-to-regexp comes from express. Show me the chain and the verified fix."
Enter
Sleep 1s

Type "npx pharos-cli trace path-to-regexp@0.1.12"
Sleep 500ms
Enter
Sleep 2.5s
Sleep 7s
