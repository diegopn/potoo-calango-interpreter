use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use potoo_calango_interpreter::{
    InputPrompt, RuntimeIo, SourceRegionKind, editor_regions, execute,
};

#[derive(Default)]
struct QuietHost(String);

impl RuntimeIo for QuietHost {
    fn write(&mut self, text: &str) {
        self.0.push_str(text);
    }
    fn read_line(&mut self, _: &InputPrompt) -> Result<String, String> {
        Err("unexpected input".into())
    }
}

struct CountingAllocator;

static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn editor_regions_do_not_copy_literal_contents() {
    let source = format!("\"{}\\n\" // comentário", "a".repeat(5 * 1024 * 1024));
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let regions = editor_regions(&source, &|| false).expect("regions should be available");
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);

    assert_eq!(regions.len(), 2);
    assert_eq!(regions[0].kind, SourceRegionKind::Literal);
    assert!(regions[0].closed);
    assert_eq!(regions[1].kind, SourceRegionKind::Comment);
    assert!(
        allocated < 64 * 1024,
        "editor regions allocated {allocated} bytes"
    );

    let source = "algoritmo teste;\nprincipal\ninteiro i;\ni = 0;\nenquanto i < 10000 faca\ni = i + 1;\nfimEnquanto\nescreval(i);\nfimPrincipal\n";
    let mut host = QuietHost::default();
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    execute(source, &mut host).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(host.0, "10000\n");
    assert!(
        allocated < 100_000,
        "simple expressions allocated {allocated} bytes"
    );

    let source = format!(
        "/* comentário\n*/ algoritmo teste;\nprincipal\ninteiro x;\n{}fimPrincipal",
        "x = x + 1;\n".repeat(10_000)
    );
    let program = potoo_calango_interpreter::parse(&source).unwrap();
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let header = potoo_calango_interpreter::editor_line(&program, &source, 2).unwrap();
    let declaration = potoo_calango_interpreter::editor_line(&program, &source, 4).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(
        header.construct,
        potoo_calango_interpreter::EditorConstruct::Program
    );
    assert_eq!(declaration.variables[0].name, "x");
    assert!(
        allocated < 16 * 1024,
        "two editor queries allocated {allocated} bytes"
    );
}
