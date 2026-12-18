export interface AuthUser {
    id: number;
    name: string;
    email: string;
}

export interface SharedProps {
    name: string;
    status: string | null;
    error: string | null;
    auth: {
        user: AuthUser | null;
        organization?: { id: number; name: string } | null;
        role?: string | null;
        abilities?: string[];
        inbox_unread?: number;
        summary_unseen?: number;
    };
    [key: string]: unknown;
}

export type ContactStatus = 'active' | 'unsubscribed' | 'bounced' | 'do_not_contact';
export type VerificationStatus = 'unverified' | 'valid' | 'risky' | 'invalid';
export type LawfulBasis = 'legitimate_interest' | 'consent';
export type SubscriberType = 'corporate' | 'individual';

export interface Contact {
    id: number;
    email: string;
    first_name: string | null;
    last_name: string | null;
    company: string | null;
    job_title: string | null;
    phone: string | null;
    website: string | null;
    industry: string | null;
    city: string | null;
    country: string | null;
    source: string | null;
    lawful_basis: LawfulBasis;
    subscriber_type: SubscriberType;
    status: ContactStatus;
    verification_status: VerificationStatus;
    verification_reason: string | null;
    verified_at: string | null;
    custom_fields: Record<string, string> | null;
    import_id: number | null;
    last_activity_at: string | null;
    created_at: string;
}

export interface Tag {
    id: number;
    name: string;
}

export interface ContactList {
    id: number;
    name: string;
    description: string | null;
    created_at: string;
}

export interface ContactActivity {
    id: number;
    kind: string;
    description: string;
    created_at: string;
}

export type SuppressionKind = 'email' | 'domain';
export type SuppressionReason =
    | 'unsubscribed'
    | 'bounced'
    | 'complaint'
    | 'do_not_contact'
    | 'manual'
    | 'data_deletion';

export interface Suppression {
    id: number;
    value: string;
    kind: SuppressionKind;
    reason: SuppressionReason;
    note: string | null;
    created_at: string;
}

export interface Paginated<T> {
    data: T[];
    current_page: number;
    last_page: number;
    total: number;
    from: number | null;
    to: number | null;
    links: { url: string | null; label: string; active: boolean }[];
}

export interface ContactFilters {
    q: string;
    status: ContactStatus | null;
    verification: VerificationStatus | null;
    tag: string | null;
    list: string | null;
    import: number | null;
    country: string;
    industry: string;
    page: number;
}

export type ImportStatus = 'uploaded' | 'previewed' | 'completed';

export interface Import {
    id: number;
    file_name: string;
    source: string;
    lawful_basis: LawfulBasis;
    subscriber_type: SubscriberType;
    duplicates: 'skip' | 'update';
    tags: string[] | null;
    status: ImportStatus;
    total_rows: number;
    valid_rows: number;
    invalid_rows: number;
    created_count: number;
    updated_count: number;
    skipped_count: number;
    suppressed_count: number;
    completed_at: string | null;
    created_at: string;
}

export type RowOutcome = 'error' | 'create' | 'update' | 'skip' | 'suppressed';

export interface ImportPreview {
    totals: { total: number; invalid: number; create: number; update: number; skip: number; suppressed: number };
    rows: { line: number; email: string; name: string; company: string; outcome: RowOutcome; errors: string[] }[];
}

export type RecordStatus = 'pending' | 'pass' | 'warn' | 'fail';

export interface Recommendation {
    record: 'SPF' | 'DKIM' | 'DMARC' | 'MX';
    status: Exclude<RecordStatus, 'pending'>;
    message: string;
}

export interface Domain {
    id: number;
    name: string;
    dkim_selector: string;
    daily_limit: number;
    spf_status: RecordStatus;
    dkim_status: RecordStatus;
    dmarc_status: RecordStatus;
    mx_status: RecordStatus;
    spf_record: string | null;
    dkim_record: string | null;
    dmarc_record: string | null;
    mx_records: { preference: number; exchange: string }[] | null;
    recommendations: Recommendation[] | null;
    checked_at: string | null;
    verified_at: string | null;
}

export type Provider = 'google' | 'microsoft' | 'zoho' | 'custom';
export type Security = 'starttls' | 'ssl' | 'none';
export type MailboxStatus = 'pending' | 'connected' | 'error' | 'paused';

export interface Preset {
    provider: Provider;
    label: string;
    smtp_host: string;
    smtp_port: number;
    smtp_security: Security;
    imap_host: string;
    imap_port: number;
    imap_security: Security;
    daily_ceiling: number;
    recommended_daily_limit: number;
    help: string;
}

export interface Mailbox {
    id: number;
    domain_id: number | null;
    email: string;
    from_name: string | null;
    reply_to: string | null;
    signature: string | null;
    provider: Provider;
    smtp_host: string | null;
    smtp_port: number | null;
    smtp_security: Security;
    smtp_username: string | null;
    imap_host: string | null;
    imap_port: number | null;
    imap_security: Security;
    imap_username: string | null;
    daily_limit: number;
    min_gap_seconds: number;
    is_active: boolean;
    status: MailboxStatus;
    last_error: string | null;
    last_checked_at: string | null;
    paused_at: string | null;
    has_smtp_password: boolean;
    has_imap_password: boolean;
    eligible: boolean;
    sent_today?: number;
}

export interface MailboxEvent {
    id: number;
    kind: string;
    level: 'info' | 'error';
    message: string;
    created_at: string;
}

export interface MailboxUsage {
    id: number;
    date: string;
    sent: number;
    bounced: number;
}
