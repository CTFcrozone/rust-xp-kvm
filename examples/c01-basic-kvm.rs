use kvm_bindings::kvm_userspace_memory_region;
use kvm_ioctls::VcpuExit;
use kvm_ioctls::{Kvm, VcpuFd, VmFd};
use vm_memory::bitmap::AtomicBitmap;
use vm_memory::mmap::NewBitmap;
use vm_memory::{Bytes, GuestAddress, GuestMemoryBackend, GuestMemoryMmap, GuestMemoryRegion};

pub type Result<T> = core::result::Result<T, Error>;
pub type Error = Box<dyn std::error::Error>; // For early dev.

fn main() -> Result<()> {
	let mem_size = 0x4000;

	let kvm = Kvm::new()?;

	let vm = kvm.create_vm()?;
	let gm = GuestMemoryMmap::<AtomicBitmap>::from_ranges(&[(GuestAddress(0), mem_size)])?;

	let mem_region = kvm_userspace_memory_region {
		slot: 0,
		guest_phys_addr: 0,
		userspace_addr: gm.get_host_address(GuestAddress(0))? as u64,
		memory_size: mem_size as u64,
		flags: 0,
	};

	unsafe {
		vm.set_user_memory_region(mem_region)?;
	}

	let code = [
		0xB8, 0x34, 0x12, // MOV AX, 0x1234
		0xF4, // HLT
	];

	gm.write(&code, GuestAddress(0))?;

	let mut vcpu = vm.create_vcpu(0)?;
	let mut vcpu_sregs = vcpu.get_sregs()?;
	vcpu_sregs.cs.base = 0;
	vcpu_sregs.cs.selector = 0;

	vcpu.set_sregs(&vcpu_sregs)?;

	vcpu.set_sregs(&vcpu_sregs)?;

	let mut regs = vcpu.get_regs()?;
	regs.rip = 0;
	vcpu.set_regs(&regs)?;

	println!("Running VM...");

	match vcpu.run()? {
		VcpuExit::Hlt => {
			let regs = vcpu.get_regs()?;
			println!("Guest RAX = {:#x}", regs.rax);
		}
		VcpuExit::InternalError => {
			let regs = vcpu.get_regs()?;
			let sregs = vcpu.get_sregs()?;
			println!("Internal error occurred!");
			println!("RIP: {:#x}", regs.rip);
			println!("RAX: {:#x}", regs.rax);
			println!("CR0: {:#x}", sregs.cr0);
		}
		r => panic!("Unexpected exit reason: {:?}", r),
	}

	Ok(())
}
