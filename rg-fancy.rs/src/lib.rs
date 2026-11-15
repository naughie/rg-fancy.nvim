mod rg;

mod search;
pub use search::SearchResponse;

mod plugin;
pub use plugin::{Grep, NeovimHandler};

pub type NeovimHandler1 = NeovimHandler<1>;
pub type NeovimHandler2 = NeovimHandler<2>;
pub type NeovimHandler3 = NeovimHandler<3>;
pub type NeovimHandler4 = NeovimHandler<4>;
pub type NeovimHandler5 = NeovimHandler<5>;
pub type NeovimHandler6 = NeovimHandler<6>;
pub type NeovimHandler7 = NeovimHandler<7>;
pub type NeovimHandler8 = NeovimHandler<8>;
pub type NeovimHandler9 = NeovimHandler<9>;
pub type NeovimHandler10 = NeovimHandler<10>;
