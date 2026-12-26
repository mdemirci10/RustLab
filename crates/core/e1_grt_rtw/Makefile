# Builds the program e1. -ffp-contract=off keeps the numbers equal to those of the simulation.
CC ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c99 -Wall -Wextra -ffp-contract=off

e1: e1.o e1_data.o grt_main.o
	$(CC) $(CFLAGS) -o $@ e1.o e1_data.o grt_main.o -lm

e1.o e1_data.o grt_main.o: e1.h rtwtypes.h

clean:
	rm -f e1 e1.o e1_data.o grt_main.o

.PHONY: clean
