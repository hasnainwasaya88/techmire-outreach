export interface AuthUser {
    id: number;
    name: string;
    email: string;
}

export interface SharedProps {
    name: string;
    status: string | null;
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
