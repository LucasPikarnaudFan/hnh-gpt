// SPDX-License-Identifier: GPL-3.0-or-later
//! Lire et ecrire des nombres petit-boutistes. Lire au-dela de la fin rend `None`, jamais une panique.

pub struct Lecteur<'a> {
    reste: &'a [u8],
}

impl<'a> Lecteur<'a> {
    pub fn new(octets: &'a [u8]) -> Self {
        Self { reste: octets }
    }
    fn prendre<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (tete, queue) = self.reste.split_first_chunk::<N>()?;
        self.reste = queue;
        Some(*tete)
    }
    pub fn reste(&self) -> usize {
        self.reste.len()
    }
    pub fn u8(&mut self) -> Option<u8> {
        self.prendre::<1>().map(|o| o[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        self.prendre().map(u16::from_le_bytes)
    }
    pub fn u24(&mut self) -> Option<u32> {
        self.prendre::<3>().map(|[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
    }
    /// Signe : le bit 23 est le signe.
    pub fn i24(&mut self) -> Option<i32> {
        self.u24().map(|x| (x << 8).cast_signed() >> 8)
    }
    pub fn u32(&mut self) -> Option<u32> {
        self.prendre().map(u32::from_le_bytes)
    }
    pub fn i32(&mut self) -> Option<i32> {
        self.prendre().map(i32::from_le_bytes)
    }
    pub fn u64(&mut self) -> Option<u64> {
        self.prendre().map(u64::from_le_bytes)
    }
    pub fn f32(&mut self) -> Option<f32> {
        self.prendre().map(f32::from_le_bytes)
    }
    pub fn f32s<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut r = [0.0; N];
        for x in &mut r {
            *x = self.f32()?;
        }
        Some(r)
    }
    pub fn quatre_u8(&mut self) -> Option<[u8; 4]> {
        self.prendre::<4>()
    }
}

pub trait Ecrire {
    fn u8(&mut self, x: u8);
    fn u16(&mut self, x: u16);
    fn u24(&mut self, x: u32);
    fn u32(&mut self, x: u32);
    fn i32(&mut self, x: i32);
    fn u64(&mut self, x: u64);
    fn f32s(&mut self, x: &[f32]);
}

impl Ecrire for Vec<u8> {
    fn u8(&mut self, x: u8) {
        self.push(x);
    }
    fn u16(&mut self, x: u16) {
        self.extend_from_slice(&x.to_le_bytes());
    }
    fn u24(&mut self, x: u32) {
        self.extend_from_slice(&x.to_le_bytes()[..3]);
    }
    fn u32(&mut self, x: u32) {
        self.extend_from_slice(&x.to_le_bytes());
    }
    fn i32(&mut self, x: i32) {
        self.extend_from_slice(&x.to_le_bytes());
    }
    fn u64(&mut self, x: u64) {
        self.extend_from_slice(&x.to_le_bytes());
    }
    fn f32s(&mut self, x: &[f32]) {
        for v in x {
            self.extend_from_slice(&v.to_le_bytes());
        }
    }
}
