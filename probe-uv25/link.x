ENTRY(reset)

MEMORY
{
  FLASH : ORIGIN = 0x08001000, LENGTH = 16K
  RAM   : ORIGIN = 0x20000000, LENGTH = 8K
}

SECTIONS
{
  .vector_table ORIGIN(FLASH) : { KEEP(*(.vector_table)) } > FLASH
  .text : { *(.text .text.*) } > FLASH
  .rodata : { *(.rodata .rodata.*) } > FLASH
  .data : { *(.data .data.*) } > RAM
  .bss (NOLOAD) : { *(.bss .bss.* COMMON) } > RAM
  /DISCARD/ : { *(.ARM.exidx .ARM.exidx.* .ARM.extab.*) }
}

ASSERT(SIZEOF(.data) == 0, "probe must not use initialised statics");
ASSERT(SIZEOF(.bss) == 0, "probe must not use zeroed statics");
