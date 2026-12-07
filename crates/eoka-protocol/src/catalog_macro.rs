macro_rules! define_operations {
    (
        $(
            $variant:ident {
                $(path: $path:literal,)?
                cmd: $cmd:literal,
                $(name: $name:literal,)?
                description: $description:literal,
                capability: $capability:ident,
                exposure: $exposure:ident,
                read_only: $read_only:literal,
                destructive: $destructive:literal
                $(, input: $input:ty)?
                $(, cli: $cli:literal)?
                $(, feature: $feature:literal)?
                , result: $result:ty
                $(, needs: $needs:ident)?
                $(, launch: $launch:literal)?
                $(, reply: $reply:ident)?
                $(, lock_free: $lock_free:literal)?
                $(,)?
            }
        ),+ $(,)?
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum OperationId {
            $($variant),+
        }

        #[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
        #[serde(tag = "cmd", content = "args")]
        pub enum Request {
            $(
                #[serde(rename = $cmd)]
                $variant$(($input))?,
            )+
        }

        pub const OPERATIONS: &[OperationSpec] = &[
            $(OperationSpec {
                id: OperationId::$variant,
                path: define_operations!(@or $cmd $(, $path)?),
                cmd: $cmd,
                name: define_operations!(@or $cmd $(, $name)?),
                description: $description,
                capability: OperationCapability::$capability,
                exposure: OperationExposure::$exposure,
                read_only: $read_only,
                destructive: $destructive,
                feature: define_operations!(@or None $(, Some($feature))?),
                needs: define_operations!(@or OperationNeeds::Page $(, OperationNeeds::$needs)?),
                auto_launch: define_operations!(@or false $(, $launch)?),
                reply: define_operations!(@or OperationReply::Unwrapped $(, OperationReply::$reply)?),
                lock_free: define_operations!(@or false $(, $lock_free)?),
            }),+
        ];

        impl OperationSpec {
            fn cli_override(&self) -> Option<&'static str> {
                match self.id {
                    $(OperationId::$variant => define_operations!(@or None $(, Some($cli))?),)+
                }
            }
        }

        pub fn request_from_cmd(cmd: &str, input: serde_json::Value) -> Result<Request, String> {
            match cmd {
                $(
                    $cmd => Ok(define_operations!(@request Request::$variant, input $(, $input)?)),
                )+
                _ => Err(format!("unknown eoka protocol command: {cmd}")),
            }
        }

        pub fn input_schema_for_cmd(cmd: &str) -> serde_json::Value {
            match cmd {
                $(
                    $cmd => define_operations!(@or closed_object_schema() $(, schema_for::<$input>())?),
                )+
                _ => closed_object_schema(),
            }
        }

        pub fn result_schema_for_cmd(cmd: &str) -> Option<serde_json::Value> {
            match cmd {
                $(
                    $cmd => Some(schema_for::<$result>()),
                )+
                _ => None,
            }
        }

        pub fn decode_result_for_cmd(cmd: &str, value: &serde_json::Value) -> Result<(), String> {
            match cmd {
                $(
                    $cmd => round_trip::<$result>(value),
                )+
                _ => Err(format!("unknown eoka protocol command: {cmd}")),
            }
        }

        impl Request {
            pub fn cmd(&self) -> &'static str {
                match self {
                    $(
                        define_operations!(@match_variant Self::$variant $(, $input)?) => $cmd,
                    )+
                }
            }
        }
    };

    (@request $variant:path, $input:ident, $ty:ty) => {{
        serde_json::from_value::<$ty>($input)
            .map($variant)
            .map_err(|error| error.to_string())?
    }};

    (@request $variant:path, $input:ident) => {{
        if $input != serde_json::json!({}) && $input != serde_json::Value::Null {
            return Err("expected empty object for zero-argument command".to_string());
        }
        $variant
    }};

    (@match_variant $variant:path, $ty:ty) => {
        $variant(_)
    };

    (@match_variant $variant:path) => {
        $variant
    };

    (@or $default:expr) => {
        $default
    };

    (@or $default:expr, $value:expr) => {
        $value
    };
}
