# SPDX-License-Identifier: Apache-2.0
# After the Makefile of sk-spell/harper-sk, copyright 2026 Branislav Klocok.
#
# Rebuild the Dutch data for Harper from OpenTaal/opentaal-hunspell.
#
#   make               fetch + build
#   make fetch         clone or update the OpenTaal source
#   make build         regenerate the data
#   make freq-classes  regenerate data/frequency/classes.tsv (after a build)
#   make check         unit tests, then hold data and plugin against hunspell
#
# To build against an existing checkout instead of cloning:
#   make build UPSTREAM=../opentaal-hunspell

OPENTAAL_URL ?= https://github.com/OpenTaal/opentaal-hunspell.git
FREQ_URL     ?= https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/nl/nl_full.txt
UPSTREAM     ?= upstream/opentaal-hunspell
DATA         ?= data
PYTHON       ?= python3
# The OpenSubtitles frequency list (content CC BY-SA 4.0). Not committed.
FREQ_LIST    ?= nl_full.txt
ACCEPTS      ?= plugin/target/release/examples/accepts

# Lazy, so that it names the checkout `make fetch` has just made.
REV = $(shell git -C $(UPSTREAM) log -1 --format='%h (%ad)' --date=short 2>/dev/null || echo unknown)

.PHONY: all fetch build freq-classes test precision coverage check

all:
	$(MAKE) fetch
	$(MAKE) build

fetch:
	@if [ -d "$(UPSTREAM)/.git" ]; then \
	  echo "updating $(UPSTREAM)"; git -C "$(UPSTREAM)" pull --ff-only; \
	else \
	  echo "cloning into $(UPSTREAM)"; git clone "$(OPENTAAL_URL)" "$(UPSTREAM)"; \
	fi

build:
	$(PYTHON) scripts/build_data.py $(UPSTREAM)/nl -o $(DATA) --source-rev "$(REV)"
	@echo "built from opentaal-hunspell $(REV)"

$(FREQ_LIST):
	curl -sSfL -o $@ "$(FREQ_URL)"

freq-classes: $(FREQ_LIST)
	$(PYTHON) scripts/freq_classes.py --dict $(DATA)/dictionary.dict \
	  --annotations $(DATA)/annotations.json --list $(FREQ_LIST) -o $(DATA)/frequency/classes.tsv

test:
	$(PYTHON) -m unittest discover -s scripts -p 'test_*.py'

precision:
	$(PYTHON) scripts/check_data.py precision --hunspell $(UPSTREAM)/nl

coverage: $(FREQ_LIST)
	cd plugin && cargo build --release --example accepts
	$(PYTHON) scripts/check_data.py coverage --hunspell $(UPSTREAM)/nl \
	  --words $(FREQ_LIST) --accepts $(ACCEPTS)

check: test precision coverage
