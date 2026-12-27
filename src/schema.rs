//! Tables as diesel sees them. `tests/schema.rs` checks these against the
//! migrations.

diesel::table! {
    accounts (id) {
        id -> Uuid,
        display_name -> Nullable<Text>,
        status -> Text,
        admin -> Bool,
        created_at -> Timestamptz,
        pronouns -> Nullable<Text>,
        guest -> Bool,
    }
}

diesel::table! {
    sign_in_methods (id) {
        id -> Uuid,
        account_id -> Uuid,
        kind -> Text,
        identifier -> Text,
        added_at -> Timestamptz,
    }
}

diesel::table! {
    devices (id) {
        id -> Uuid,
        account_id -> Uuid,
        code_hash -> Bytea,
        signed_in_at -> Timestamptz,
        last_used_at -> Timestamptz,
        name -> Text,
    }
}

diesel::table! {
    email_links (id) {
        id -> Uuid,
        address -> Text,
        code_hash -> Bytea,
        purpose -> Text,
        account_id -> Nullable<Uuid>,
        expires_at -> Timestamptz,
        used_at -> Nullable<Timestamptz>,
        return_page -> Text,
    }
}

diesel::table! {
    discord_attempts (id) {
        id -> Uuid,
        code_hash -> Bytea,
        purpose -> Text,
        account_id -> Nullable<Uuid>,
        return_page -> Text,
        expires_at -> Timestamptz,
    }
}

diesel::table! {
    server_settings (id) {
        id -> Int4,
        sign_ups_open -> Bool,
    }
}

diesel::table! {
    request_counts (key, window_start) {
        key -> Text,
        window_start -> Timestamptz,
        count -> Int4,
    }
}

diesel::table! {
    content (hash) {
        hash -> Bytea,
        kind -> Text,
        body -> Text,
    }
}

diesel::table! {
    library (id) {
        id -> Uuid,
        owner_id -> Uuid,
        content_hash -> Bytea,
        pack_id -> Nullable<Uuid>,
        name -> Text,
        added_at -> Timestamptz,
        updated_at -> Nullable<Timestamptz>,
        link -> Nullable<Text>,
        public -> Bool,
    }
}

diesel::table! {
    sessions (id) {
        id -> Uuid,
        code -> Text,
        owner_id -> Uuid,
        pack_hash -> Nullable<Bytea>,
        script_hash -> Nullable<Bytea>,
        script_name -> Nullable<Text>,
        created_at -> Timestamptz,
        version -> Int8,
        format_version -> Int4,
        state -> Text,
        night_messages -> Text,
        recent_commands -> Array<Uuid>,
        storyteller_gone_since -> Nullable<Timestamptz>,
        held_until -> Nullable<Timestamptz>,
        votes -> Text,
        in_person -> Bool,
    }
}

diesel::table! {
    last_choices (owner_id) {
        owner_id -> Uuid,
        pack_id -> Uuid,
        script_id -> Uuid,
    }
}

diesel::table! {
    session_members (session_id, account_id) {
        session_id -> Uuid,
        account_id -> Uuid,
        part -> Text,
    }
}

diesel::table! {
    messages (id) {
        id -> Uuid,
        session_id -> Uuid,
        account_id -> Uuid,
        body -> Text,
        sent_at -> Timestamptz,
        channel -> Text,
        with_id -> Nullable<Uuid>,
    }
}

diesel::table! {
    preferences (account_id) {
        account_id -> Uuid,
        chosen -> Text,
    }
}

diesel::table! {
    pictures (account_id) {
        account_id -> Uuid,
        kind -> Text,
        bytes -> Bytea,
        changed_at -> Timestamptz,
    }
}

diesel::table! {
    vote_settings (account_id) {
        account_id -> Uuid,
        per_seat_ms -> Int4,
        countdown -> Bool,
    }
}

diesel::joinable!(sign_in_methods -> accounts (account_id));
diesel::joinable!(devices -> accounts (account_id));
diesel::allow_tables_to_appear_in_same_query!(accounts, sign_in_methods, devices);
diesel::allow_tables_to_appear_in_same_query!(email_links, sign_in_methods);
diesel::joinable!(library -> content (content_hash));
diesel::allow_tables_to_appear_in_same_query!(content, library, sessions);
diesel::joinable!(session_members -> sessions (session_id));
diesel::allow_tables_to_appear_in_same_query!(session_members, sessions);
