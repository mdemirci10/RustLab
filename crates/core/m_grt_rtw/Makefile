# Builds the program m. -ffp-contract=off keeps the numbers equal to those of the simulation.
CC ?= cc
CFLAGS ?= -O2
CFLAGS += -std=c99 -Wall -Wextra -ffp-contract=off

m: m.o m_data.o grt_main.o
	$(CC) $(CFLAGS) -o $@ m.o m_data.o grt_main.o -lm

m.o m_data.o grt_main.o: m.h rtwtypes.h

clean:
	rm -f m m.o m_data.o grt_main.o

.PHONY: clean
