# Sourced by demo.tape in a hidden block. Shadows npx with a function that plays
# back saved real pharos output, so recording the GIF never needs the network.
# audit-output.txt and trace-output.txt were captured from a small demo project
# (express 4.21.2, axios 1.7.9, karma 6.4.4, eslint 8.57.0) in a 120-column terminal.

# Mimics pharos's stderr spinner: spin <message> <ticks of 80ms>
spin() {
  local frames=(⠁ ⠂ ⠄ ⡀ ⢀ ⠠ ⠐ ⠈) i
  for ((i = 0; i < $2; i++)); do
    printf '\r\033[36m%s\033[0m %s' "${frames[i % 8]}" "$1"
    sleep 0.08
  done
  printf '\r\033[2K'
}

stream() {
  while IFS= read -r line; do
    printf '%b\n' "$line"
    sleep 0.03
  done < "$1"
}

npx() {
  case "$*" in
    *audit*)
      spin "Checking 248 packages against OSV.dev…" 20
      local package step=0
      for package in axios@1.7.9 body-parser@1.20.3 glob@7.2.3 path-to-regexp@0.1.12 qs@6.13.0; do
        step=$((step + 1))
        spin "Working out fixes ($step/5): $package" 5
      done
      stream ./audit-output.txt
      ;;
    *trace*)
      spin "Looking up path-to-regexp@0.1.12 on OSV.dev…" 12
      stream ./trace-output.txt
      ;;
  esac
}
