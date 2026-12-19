use crate::CorrectionError;

/// Directional rates from the intended word to the typed word. Each matrix is
/// row-major over a-z, apostrophe and the start boundary, in that order.
#[derive(Debug)]
pub struct EditModel {
    rates: Box<[f64]>,
}

impl EditModel {
    pub const VERSION: u32 = 1;
    pub const START: usize = 27;
    pub const WIDTH: usize = Self::START + 1;
    pub const MATRIX: usize = Self::WIDTH * Self::WIDTH;
    pub const INSERT: usize = 0;
    pub const DELETE: usize = Self::MATRIX;
    pub const SUBSTITUTE: usize = 2 * Self::MATRIX;
    pub const SWAP: usize = 3 * Self::MATRIX;
    pub const CELLS: usize = 4 * Self::MATRIX;

    pub fn symbol(byte: u8) -> Option<usize> {
        match byte {
            b'a'..=b'z' => Some(usize::from(byte - b'a')),
            b'\'' => Some(26),
            _ => None,
        }
    }

    pub fn rates(&self) -> &[f64] {
        &self.rates
    }

    pub fn supported(cell: usize) -> bool {
        let left = cell % Self::MATRIX / Self::WIDTH;
        let right = cell % Self::WIDTH;
        cell < Self::CELLS
            && right != Self::START
            && (cell < Self::SUBSTITUTE || (left != Self::START && left != right))
    }

    #[cfg(feature = "writer")]
    pub fn from_rates(rates: Vec<f64>) -> Result<Self, CorrectionError> {
        Self::validate(rates)
    }

    #[cfg(feature = "writer")]
    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(4 + Self::CELLS * 8);
        bytes.extend(Self::VERSION.to_le_bytes());
        for rate in &self.rates {
            bytes.extend(rate.to_le_bytes());
        }
        bytes
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, CorrectionError> {
        let Some(payload) = bytes.strip_prefix(&Self::VERSION.to_le_bytes()) else {
            return Err(CorrectionError::InvalidEditModel);
        };
        if payload.len() != Self::CELLS * 8 {
            return Err(CorrectionError::InvalidEditModel);
        }
        let (rates, _) = payload.as_chunks::<8>();
        Self::validate(rates.iter().copied().map(f64::from_le_bytes).collect())
    }

    fn validate(rates: Vec<f64>) -> Result<Self, CorrectionError> {
        if rates.len() != Self::CELLS
            || !rates.iter().enumerate().all(|(cell, &rate)| {
                if Self::supported(cell) {
                    rate > 0.0 && rate < 1.0
                } else {
                    rate.to_bits() == 0
                }
            })
        {
            return Err(CorrectionError::InvalidEditModel);
        }
        Ok(Self {
            rates: rates.into_boxed_slice(),
        })
    }
}
