# SPDX-License-Identifier: GPL-3.0-only
.PHONY: srpm
srpm:
	dnf install -y rust cargo rpm-build jq git tar gzip
	sh packaging/rpm/make-srpm.sh "$(outdir)"
