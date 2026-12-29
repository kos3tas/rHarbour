//! Pointers of the language (`HB_IT_POINTER`): addresses of libraries,
//! library functions and foreign objects.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;

/// An address that may own what it points to: the resource is dropped with
/// the last copy of the pointer, or earlier by [`Pointer::release`].
pub struct Pointer {
    address: Cell<usize>,
    resource: RefCell<Option<Box<dyn Any>>>,
}

impl Pointer {
    /// A plain address.
    pub fn new(address: usize) -> Self {
        Pointer {
            address: Cell::new(address),
            resource: RefCell::new(None),
        }
    }

    /// An address with the resource behind it.
    pub fn owning(address: usize, resource: impl Any) -> Self {
        Pointer {
            address: Cell::new(address),
            resource: RefCell::new(Some(Box::new(resource))),
        }
    }

    pub fn address(&self) -> usize {
        self.address.get()
    }

    /// Makes it a null pointer and drops the resource; the old address.
    pub fn release(&self) -> usize {
        let resource = self.resource.borrow_mut().take();
        drop(resource);
        self.address.replace(0)
    }

    /// Runs `f` with the resource when it is a `T`.
    pub fn with<T: Any, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        let resource = self.resource.borrow();
        resource.as_ref()?.downcast_ref::<T>().map(f)
    }

    /// The text of `hb_itemString()`: `0x` and all digits of the address.
    pub fn text(&self) -> String {
        let digits = usize::BITS as usize / 4;
        format!("0x{:0digits$X}", self.address())
    }
}

impl PartialEq for Pointer {
    fn eq(&self, other: &Self) -> bool {
        self.address() == other.address()
    }
}

impl fmt::Debug for Pointer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pointer({})", self.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn a_resource_ends_with_its_pointer() {
        let alive = Rc::new(());
        let pointer = Pointer::owning(16, Rc::clone(&alive));
        assert_eq!(Rc::strong_count(&alive), 2);
        assert_eq!(pointer.with::<Rc<()>, _>(|_| 1), Some(1));
        assert_eq!(pointer.with::<String, _>(|_| 1), None);
        assert_eq!(pointer.release(), 16);
        assert_eq!(Rc::strong_count(&alive), 1);
        assert_eq!(pointer, Pointer::new(0));
        assert!(pointer.text().starts_with("0x00"));
    }
}
