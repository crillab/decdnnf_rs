#![doc = include_str!("../README.md")]

mod algorithms;
pub use algorithms::DecisionDNNFChecker;
pub use algorithms::DirectAccessEngine;
pub use algorithms::EquivalentNodesMerging;
pub use algorithms::ModelCounter;
pub use algorithms::ModelEnumerator;
pub use algorithms::ModelFinder;
pub use algorithms::ModelSampler;
pub use algorithms::OrderedDirectAccessEngine;
pub use algorithms::OrphanFinder;
pub use algorithms::ParallelModelEnumerator;

mod core;
pub use core::semiring;
pub use core::Assumptions;
pub use core::CNFFormula;
pub use core::DecisionDNNF;
pub use core::Edge;
pub use core::EdgeIndex;
pub use core::FreeVariables;
pub use core::Literal;
pub use core::Monoid;
pub use core::Node;
pub use core::NodeIndex;
pub use core::OrFreeVariables;
pub use core::Semiring;
pub use core::SemiringInteger;

mod io;
pub use io::BinaryReader;
pub use io::BinaryWriter;
pub use io::C2dWriter;
pub use io::D4Reader;
pub use io::D4Writer;
pub use io::DecisionDNNFReader;
pub use io::DecisionDNNFWriter;
pub use io::DimacsCNFReader;
pub use io::SemiringJSON;
pub use io::SmartReader;
