#!/bin/sh
# This file is part of OpenOHL. Copyright (C) 2026 the OpenOHL contributors.
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Starts the database (`docker-entrypoint.sh`, the PostgreSQL image's own
# start, with the arguments given) unless a password is still the
# example's or empty: those of secrets.example/ are public. Looked at
# before every start: the image sets the passwords once, when its data
# folder is new.
set -eu
for file in "$POSTGRES_PASSWORD_FILE" "$OHL_DB_PASSWORD_FILE"; do
    case "$(cat "$file")" in
    "" | *EXAMPLE-ONLY*)
        echo "$(basename "$file"): empty or still the example's password. Put a password of your" >&2
        echo "own into deploy/compose/secrets/$(basename "$file").txt and start again." >&2
        exit 1
        ;;
    esac
done
exec docker-entrypoint.sh "$@"
