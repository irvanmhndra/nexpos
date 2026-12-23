//! The states things move through. The database stores the text, and its CHECK
//! constraints allow the same values.

use std::str::FromStr;

/// Text that isn't one of an enum's values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown {what}: {value:?}")]
pub struct UnknownValue {
    what: &'static str,
    value: String,
}

/// An enum stored as text, with the text written once.
macro_rules! text_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text),+
                }
            }
        }

        impl FromStr for $name {
            type Err = UnknownValue;

            fn from_str(value: &str) -> Result<Self, UnknownValue> {
                match value {
                    $($text => Ok(Self::$variant),)+
                    _ => Err(UnknownValue { what: stringify!($name), value: value.to_owned() }),
                }
            }
        }

        impl TryFrom<String> for $name {
            type Error = UnknownValue;

            fn try_from(value: String) -> Result<Self, UnknownValue> {
                value.parse()
            }
        }
    };
}

text_enum! {
    OrderStatus {
        Draft = "draft",
        Confirmed = "confirmed",
        Completed = "completed",
        Cancelled = "cancelled",
        Voided = "voided",
    }
}

text_enum! {
    /// How much of an order is paid.
    PaymentStatus {
        Unpaid = "unpaid",
        Partial = "partial",
        Paid = "paid",
        Refunded = "refunded",
    }
}

text_enum! {
    /// Where a single payment stands.
    PaymentState {
        Pending = "pending",
        Completed = "completed",
        PartiallyRefunded = "partially_refunded",
        Refunded = "refunded",
        Failed = "failed",
    }
}

text_enum! {
    FulfillmentType {
        Counter = "counter",
        Delivery = "delivery",
    }
}

text_enum! {
    /// How far a delivery is.
    FulfillmentStatus {
        Pending = "pending",
        Processing = "processing",
        Shipped = "shipped",
        Delivered = "delivered",
    }
}

text_enum! {
    PurchaseOrderStatus {
        Draft = "draft",
        Ordered = "ordered",
        Partial = "partial",
        Received = "received",
        Cancelled = "cancelled",
    }
}

text_enum! {
    OpnameStatus {
        InProgress = "in_progress",
        Completed = "completed",
        Cancelled = "cancelled",
    }
}

text_enum! {
    /// What a stock movement did. `Adjust` sets the quantity outright.
    MovementKind {
        In = "IN",
        Out = "OUT",
        Adjust = "ADJUST",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips_and_unknown_text_is_refused() {
        assert_eq!("in_progress".parse(), Ok(OpnameStatus::InProgress));
        assert_eq!(OpnameStatus::InProgress.as_str(), "in_progress");
        assert_eq!(
            "Draft".parse::<OrderStatus>().unwrap_err().to_string(),
            "unknown OrderStatus: \"Draft\""
        );
    }
}
