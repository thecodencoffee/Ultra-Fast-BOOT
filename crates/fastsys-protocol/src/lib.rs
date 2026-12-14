//! Fixed-capacity SPSC ring buffer primitives.
//!
//! Exactly one producer and one consumer endpoint are created. Push and pop
//! do not allocate. Release/Acquire index pairs publish payload ownership.
use fastsys_types::FastsysError;
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct RingInner<T> {
    slots: Box<[UnsafeCell<MaybeUninit<T>>]>,
    capacity: usize,
    mask: usize,
    read_position: AtomicUsize,
    write_position: AtomicUsize,
}

// SAFETY: The endpoint split creates exactly one producer and one consumer.
// Only the producer writes a slot after Acquire-observing the consumer's
// Release read index; only the consumer reads after Acquire-observing the
// producer's Release write index. Endpoints are not Clone and mutating methods
// require exclusive endpoint borrows. T: Send allows values to cross threads.
unsafe impl<T: Send> Sync for RingInner<T> {}

impl<T> Drop for RingInner<T> {
    fn drop(&mut self) {
        let read = self.read_position.load(Ordering::Relaxed);
        let write = self.write_position.load(Ordering::Relaxed);
        let queued = write.wrapping_sub(read);
        if queued > self.capacity {
            return;
        }
        for offset in 0..queued {
            let index = read.wrapping_add(offset) & self.mask;
            // SAFETY: Final Arc destruction excludes all concurrent operations. The published
            // read..write interval contains precisely the initialized unread slots; occupancy
            // cannot exceed capacity, and each slot is uniquely owned by this destructor.
            unsafe {
                (*self.slots[index].get()).assume_init_drop();
            }
        }
    }
}

/// Unique producer endpoint of an SPSC queue.
pub struct SpscProducer<T> {
    inner: Arc<RingInner<T>>,
    position: usize,
}
/// Unique consumer endpoint of an SPSC queue.
pub struct SpscConsumer<T> {
    inner: Arc<RingInner<T>>,
    position: usize,
}

/// Allocates an SPSC ring. Capacity must be a power of two and at least two.
pub fn spsc<T: Send>(capacity: usize) -> Result<(SpscProducer<T>, SpscConsumer<T>), FastsysError> {
    if capacity < 2 || !capacity.is_power_of_two() || capacity > isize::MAX as usize / 2 {
        return Err(FastsysError::InvalidArgument(
            "SPSC capacity must be a power of two between 2 and isize::MAX / 2",
        ));
    }
    let mut slots = Vec::new();
    slots
        .try_reserve_exact(capacity)
        .map_err(|_| FastsysError::AllocationFailed)?;
    for _ in 0..capacity {
        slots.push(UnsafeCell::new(MaybeUninit::uninit()));
    }
    let inner = Arc::new(RingInner {
        slots: slots.into_boxed_slice(),
        capacity,
        mask: capacity - 1,
        read_position: AtomicUsize::new(0),
        write_position: AtomicUsize::new(0),
    });
    Ok((
        SpscProducer {
            inner: Arc::clone(&inner),
            position: 0,
        },
        SpscConsumer { inner, position: 0 },
    ))
}

impl<T: Send> SpscProducer<T> {
    /// Pushes a value or returns ownership of it when the queue is full.
    pub fn push(&mut self, value: T) -> Result<(), T> {
        let read = self.inner.read_position.load(Ordering::Acquire);
        if self.position.wrapping_sub(read) >= self.inner.capacity {
            return Err(value);
        }
        let index = self.position & self.inner.mask;
        // SAFETY: Acquire read-position proves the consumer released this slot for reuse.
        // The unique producer owns the slot. Release publication happens only after writing.
        unsafe {
            (*self.inner.slots[index].get()).write(value);
        }
        self.position = self.position.wrapping_add(1);
        self.inner
            .write_position
            .store(self.position, Ordering::Release);
        Ok(())
    }

    /// Returns the configured capacity in elements.
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }
}

impl<T: Send> SpscConsumer<T> {
    /// Pops the oldest value or returns None when empty.
    pub fn pop(&mut self) -> Option<T> {
        let write = self.inner.write_position.load(Ordering::Acquire);
        if self.position == write {
            return None;
        }
        let index = self.position & self.inner.mask;
        // SAFETY: Acquire write-position proves producer initialized the slot before publishing.
        // The unique consumer moves the value out, then releases reuse by publishing read-position.
        let value = unsafe { (*self.inner.slots[index].get()).assume_init_read() };
        self.position = self.position.wrapping_add(1);
        self.inner
            .read_position
            .store(self.position, Ordering::Release);
        Some(value)
    }

    /// Returns the configured capacity in elements.
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_empty_and_wraparound() {
        let (mut producer, mut consumer) = spsc(4).unwrap();
        assert_eq!(consumer.pop(), None);
        for value in 0..4 {
            assert_eq!(producer.push(value), Ok(()));
        }
        assert_eq!(producer.push(99), Err(99));
        assert_eq!(consumer.pop(), Some(0));
        assert_eq!(producer.push(4), Ok(()));
        for expected in 1..5 {
            assert_eq!(consumer.pop(), Some(expected));
        }
        assert_eq!(consumer.pop(), None);
    }

    #[test]
    fn rejects_invalid_capacity() {
        assert!(spsc::<u8>(1).is_err());
        assert!(spsc::<u8>(3).is_err());
    }

    #[test]
    fn transfers_ordered_values_across_threads() {
        let (mut producer, mut consumer) = spsc(64).unwrap();
        let producer_thread = std::thread::spawn(move || {
            for value in 0..10_000u64 {
                let mut pending = value;
                loop {
                    match producer.push(pending) {
                        Ok(()) => break,
                        Err(returned) => {
                            pending = returned;
                            std::thread::yield_now();
                        }
                    }
                }
            }
        });
        let consumer_thread = std::thread::spawn(move || {
            for expected in 0..10_000u64 {
                loop {
                    if let Some(value) = consumer.pop() {
                        assert_eq!(value, expected);
                        break;
                    }
                    std::thread::yield_now();
                }
            }
        });
        producer_thread.join().unwrap();
        consumer_thread.join().unwrap();
    }
}
