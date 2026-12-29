#!/bin/sh
for arg; do
    case "$arg" in
        [-/][oO][uU][tT]:*) : >"${arg#*:}" ;;
    esac
done
