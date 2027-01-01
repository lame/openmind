#!/bin/sh
# Stands in front of rustc. Writing out macros is not in stable Rust, so this one run is allowed it.
# Set for all of cargo, the variable would make it compile many packages again.
case " $* " in
  *" -Zunpretty=expanded "*) export RUSTC_BOOTSTRAP=1 ;;
esac
exec "$@"
