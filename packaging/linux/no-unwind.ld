/* A tenth of the program would say how to unwind a panic, and a panic ends it at once. */
SECTIONS { /DISCARD/ : { *(.eh_frame) } } INSERT AFTER .text;
