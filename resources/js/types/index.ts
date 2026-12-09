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
    };
    [key: string]: unknown;
}

export interface Contact {
    id: number;
    email: string;
    first_name: string | null;
    last_name: string | null;
    company: string | null;
    job_title: string | null;
    status: string;
    created_at: string;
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
