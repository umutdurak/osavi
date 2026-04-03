TARGET = aarch64-unknown-none
KERNEL = target/$(TARGET)/release/osavi
KERNEL_IMG = kernel8.img
OBJCOPY = $(shell find $(shell rustc --print sysroot) -name llvm-objcopy | head -n 1)

all: $(KERNEL_IMG)

$(KERNEL_IMG): $(KERNEL)
	$(OBJCOPY) -O binary $(KERNEL) $(KERNEL_IMG)

$(KERNEL):
	python3 tools/xml_compiler.py
	cargo build --release

qemu: $(KERNEL_IMG)
	qemu-system-aarch64 -M raspi3b -serial stdio -kernel $(KERNEL_IMG) -display none

clean:
	cargo clean
	rm -f $(KERNEL_IMG)
	rm -rf deploy

package: all
	python3 tools/arinc665_packager.py

flash: package
	python3 tools/sd_flasher.py
