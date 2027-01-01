TARGET = aarch64-unknown-none
KERNEL = target/$(TARGET)/release/osavi
KERNEL_IMG = kernel8.img
OBJCOPY = $(shell find $(shell rustc --print sysroot) -name llvm-objcopy | head -n 1)

C_APPS = $(wildcard apps/*.c)
C_OBJS = $(C_APPS:.c=.o)
CLANG ?= clang
CFLAGS = --target=aarch64-none-elf -mcpu=cortex-a53 -ffreestanding -O2 -Wall -I./include

all: $(KERNEL_IMG)

$(KERNEL_IMG): $(KERNEL)
	$(OBJCOPY) -O binary $(KERNEL) $(KERNEL_IMG)

$(KERNEL): $(C_OBJS)
	python3 tools/xml_compiler.py
	RUSTFLAGS="-C link-arg=-Tsrc/link.ld -C target-feature=+strict-align $(foreach obj,$(C_OBJS),-C link-arg=$(PWD)/$(obj))" cargo build --release

%.o: %.c
	$(CLANG) $(CFLAGS) -c $< -o $@

qemu: $(KERNEL_IMG)
	qemu-system-aarch64 -M raspi3b -serial stdio -kernel $(KERNEL_IMG) -display none -no-reboot

deps:
	python3 tools/bootstrap.py

hil: $(KERNEL_IMG)
	python3 tools/bootstrap.py
	python3 tools/hil_qemu.py --seconds 60

qemu-test: $(KERNEL_IMG)
	qemu-system-aarch64 -M raspi3b -serial stdio -kernel $(KERNEL_IMG) -display none -no-reboot \
	    2>/dev/null & QPID=$$!; sleep 5; kill $$QPID 2>/dev/null

clean:
	cargo clean
	rm -f $(KERNEL_IMG)
	rm -rf deploy
	rm -f apps/*.o

.PHONY: all qemu hil deps qemu-test clean package flash

package: all
	python3 tools/arinc665_packager.py

flash: package
	python3 tools/sd_flasher.py
