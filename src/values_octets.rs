crate::macros::gtpv2c_octets! {
    /// STN-SR (TS 29.280), as octets.
    StnSr "STN-SR" "TS 29.280";
    /// SRVCC Cause (TS 29.280), as octets.
    SrvccCause "SRVCC Cause" "TS 29.280";
    /// Protocol Configuration Options (PCO) (§8.13), as octets.
    Pco "Protocol Configuration Options (PCO)" "8.13", secret;
    /// Flow Quality of Service (Flow QoS) (§8.16), as octets.
    FlowQualityOfService "Flow Quality of Service (Flow QoS)" "8.16";
    /// TMSI (§8.23), as octets.
    Tmsi "TMSI" "8.23";
    /// Global CN-Id (§8.24), as octets.
    GlobalCnId "Global CN-Id" "8.24";
    /// S103 PDN Data Forwarding Info (S103PDF) (§8.25), as octets.
    S103pdf "S103 PDN Data Forwarding Info (S103PDF)" "8.25";
    /// S1-U Data Forwarding Info (S1UDF) (§8.26), as octets.
    S1udf "S1-U Data Forwarding Info (S1UDF)" "8.26";
    /// Procedure Transaction ID (§8.35), as octets.
    ProcedureTransactionId "Procedure Transaction ID" "8.35";
    /// MM Context (GSM Key and Triplets) (§8.38), as octets.
    MmContextGsmKeyAndTriplets "MM Context (GSM Key and Triplets)" "8.38", secret;
    /// MM Context (UMTS Key, Used Cipher and Quintuplets) (§8.38), as octets.
    MmContextUmtsKeyUsedCipherAndQuintuplets "MM Context (UMTS Key, Used Cipher and Quintuplets)" "8.38", secret;
    /// MM Context (GSM Key, Used Cipher and Quintuplets) (§8.38), as octets.
    MmContextGsmKeyUsedCipherAndQuintuplets "MM Context (GSM Key, Used Cipher and Quintuplets)" "8.38", secret;
    /// MM Context (UMTS Key and Quintuplets) (§8.38), as octets.
    MmContextUmtsKeyAndQuintuplets "MM Context (UMTS Key and Quintuplets)" "8.38", secret;
    /// MM Context (UMTS Key, Quadruplets and Quintuplets) (§8.38), as octets.
    MmContextUmtsKeyQuadrupletsAndQuintuplets "MM Context (UMTS Key, Quadruplets and Quintuplets)" "8.38", secret;
    /// PDU Numbers (§8.40), as octets.
    PduNumbers "PDU Numbers" "8.40";
    /// P-TMSI (§8.41), as octets.
    PTmsi "P-TMSI" "8.41";
    /// P-TMSI Signature (§8.42), as octets.
    PTmsiSignature "P-TMSI Signature" "8.42";
    /// Hop Counter (§8.43), as octets.
    HopCounter "Hop Counter" "8.43";
    /// Trace Reference (§8.45), as octets.
    TraceReference "Trace Reference" "8.45";
    /// Complete Request Message (§8.46), as octets.
    CompleteRequestMessage "Complete Request Message" "8.46", secret;
    /// GUTI (§8.47), as octets.
    Guti "GUTI" "8.47";
    /// F-Container (§8.48), as octets.
    FContainer "F-Container" "8.48", secret;
    /// F-Cause (§8.49), as octets.
    FCause "F-Cause" "8.49";
    /// Target Identification (§8.51), as octets.
    TargetIdentification "Target Identification" "8.51";
    /// Packet Flow ID (§8.53), as octets.
    PacketFlowId "Packet Flow ID" "8.53";
    /// RAB Context (§8.54), as octets.
    RabContext "RAB Context" "8.54";
    /// Source RNC PDCP Context Info (§8.55), as octets.
    SourceRncPdcpContextInfo "Source RNC PDCP Context Info" "8.55";
    /// Source Identification (§8.59), as octets.
    SourceIdentification "Source Identification" "8.59";
    /// Change Reporting Action (§8.61), as octets.
    ChangeReportingAction "Change Reporting Action" "8.61";
    /// Channel needed (§8.63), as octets.
    ChannelNeeded "Channel needed" "8.63";
    /// eMLPP Priority (§8.64), as octets.
    EmlppPriority "eMLPP Priority" "8.64";
    /// Transaction Identifier (TI) (§8.68), as octets.
    Ti "Transaction Identifier (TI)" "8.68";
    /// MBMS Session Duration (§8.69), as octets.
    MbmsSessionDuration "MBMS Session Duration" "8.69";
    /// MBMS Service Area (§8.70), as octets.
    MbmsServiceArea "MBMS Service Area" "8.70";
    /// MBMS Session Identifier (§8.71), as octets.
    MbmsSessionIdentifier "MBMS Session Identifier" "8.71";
    /// MBMS Flow Identifier (§8.72), as octets.
    MbmsFlowIdentifier "MBMS Flow Identifier" "8.72";
    /// MBMS IP Multicast Distribution (§8.73), as octets.
    MbmsIpMulticastDistribution "MBMS IP Multicast Distribution" "8.73";
    /// MBMS Distribution Acknowledge (§8.74), as octets.
    MbmsDistributionAcknowledge "MBMS Distribution Acknowledge" "8.74";
    /// RFSP Index (§8.77), as octets.
    RfspIndex "RFSP Index" "8.77";
    /// User CSG Information (UCI) (§8.75), as octets.
    Uci "User CSG Information (UCI)" "8.75";
    /// CSG Information Reporting Action (§8.76), as octets.
    CsgInformationReportingAction "CSG Information Reporting Action" "8.76";
    /// CSG ID (§8.78), as octets.
    CsgId "CSG ID" "8.78";
    /// CSG Membership Indication (CMI) (§8.79), as octets.
    Cmi "CSG Membership Indication (CMI)" "8.79";
    /// Service indicator (§8.80), as octets.
    ServiceIndicator "Service indicator" "8.80";
    /// Detach Type (§8.81), as octets.
    DetachType "Detach Type" "8.81";
    /// Local Distinguished Name (LDN) (§8.82), as octets.
    Ldn "Local Distinguished Name (LDN)" "8.82";
    /// MBMS Time to Data Transfer (§8.84), as octets.
    MbmsTimeToDataTransfer "MBMS Time to Data Transfer" "8.84";
    /// Throttling (§8.85), as octets.
    Throttling "Throttling" "8.85";
    /// Temporary Mobile Group Identity (TMGI) (§8.89), as octets.
    Tmgi "Temporary Mobile Group Identity (TMGI)" "8.89";
    /// Additional MM context for SRVCC (§8.90), as octets.
    AdditionalMmContextForSrvcc "Additional MM context for SRVCC" "8.90";
    /// Additional flags for SRVCC (§8.91), as octets.
    AdditionalFlagsForSrvcc "Additional flags for SRVCC" "8.91";
    /// MDT Configuration (§8.93), as octets.
    MdtConfiguration "MDT Configuration" "8.93";
    /// Additional Protocol Configuration Options (APCO) (§8.94), as octets.
    Apco "Additional Protocol Configuration Options (APCO)" "8.94", secret;
    /// Absolute Time of MBMS Data Transfer (§8.95), as octets.
    AbsoluteTimeOfMbmsDataTransfer "Absolute Time of MBMS Data Transfer" "8.95";
    /// H(e)NB Information Reporting (§8.96), as octets.
    HENbInformationReporting "H(e)NB Information Reporting" "8.96";
    /// IPv4 Configuration Parameters (IP4CP) (§8.97), as octets.
    Ip4cp "IPv4 Configuration Parameters (IP4CP)" "8.97";
    /// Change to Report Flags (§8.98), as octets.
    ChangeToReportFlags "Change to Report Flags" "8.98";
    /// Action Indication (§8.99), as octets.
    ActionIndication "Action Indication" "8.99";
    /// TWAN Identifier (§8.100), as octets.
    TwanIdentifier "TWAN Identifier" "8.100";
    /// ULI Timestamp (§8.101), as octets.
    UliTimestamp "ULI Timestamp" "8.101";
    /// MBMS Flags (§8.102), as octets.
    MbmsFlags "MBMS Flags" "8.102";
    /// RAN/NAS Cause (§8.103), as octets.
    RanNasCause "RAN/NAS Cause" "8.103";
    /// CN Operator Selection Entity (§8.104), as octets.
    CnOperatorSelectionEntity "CN Operator Selection Entity" "8.104";
    /// Trusted WLAN Mode Indication (§8.105), as octets.
    TrustedWlanModeIndication "Trusted WLAN Mode Indication" "8.105";
    /// Node Number (§8.106), as octets.
    NodeNumber "Node Number" "8.106";
    /// Node Identifier (§8.107), as octets.
    NodeIdentifier "Node Identifier" "8.107";
    /// Presence Reporting Area Action (§8.108), as octets.
    PresenceReportingAreaAction "Presence Reporting Area Action" "8.108";
    /// Presence Reporting Area Information (§8.109), as octets.
    PresenceReportingAreaInformation "Presence Reporting Area Information" "8.109";
    /// TWAN Identifier Timestamp (§8.110), as octets.
    TwanIdentifierTimestamp "TWAN Identifier Timestamp" "8.110";
    /// Metric (§8.113), as octets.
    Metric "Metric" "8.113";
    /// Sequence Number (§8.114), as octets.
    SequenceNumber "Sequence Number" "8.114";
    /// APN and Relative Capacity (§8.115), as octets.
    ApnAndRelativeCapacity "APN and Relative Capacity" "8.115";
    /// WLAN Offloadability Indication (§8.116), as octets.
    WlanOffloadabilityIndication "WLAN Offloadability Indication" "8.116";
    /// Paging and Service Information (§8.117), as octets.
    PagingAndServiceInformation "Paging and Service Information" "8.117";
    /// Millisecond Time Stamp (§8.119), as octets.
    MillisecondTimeStamp "Millisecond Time Stamp" "8.119";
    /// Monitoring Event Information (§8.120), as octets.
    MonitoringEventInformation "Monitoring Event Information" "8.120";
    /// ECGI List (§8.121), as octets.
    EcgiList "ECGI List" "8.121";
    /// Remote User ID (§8.123), as octets.
    RemoteUserId "Remote User ID" "8.123";
    /// Remote UE IP information (§8.124), as octets.
    RemoteUeIpInformation "Remote UE IP information" "8.124";
    /// CIoT Optimizations Support Indication (§8.125), as octets.
    CiotOptimizationsSupportIndication "CIoT Optimizations Support Indication" "8.125";
    /// Header Compression Configuration (§8.127), as octets.
    HeaderCompressionConfiguration "Header Compression Configuration" "8.127";
    /// Extended Protocol Configuration Options (ePCO) (§8.128), as octets.
    ExtendedProtocolConfigurationOptions "Extended Protocol Configuration Options (ePCO)" "8.128", secret;
    /// Serving PLMN Rate Control (§8.129), as octets.
    ServingPlmnRateControl "Serving PLMN Rate Control" "8.129";
    /// Counter (§8.130), as octets.
    Counter "Counter" "8.130";
    /// Mapped UE Usage Type (§8.131), as octets.
    MappedUeUsageType "Mapped UE Usage Type" "8.131";
    /// Secondary RAT Usage Data Report (§8.132), as octets.
    SecondaryRatUsageDataReport "Secondary RAT Usage Data Report" "8.132";
    /// UP Function Selection Indication Flags (§8.133), as octets.
    UpFunctionSelectionIndicationFlags "UP Function Selection Indication Flags" "8.133";
    /// Maximum Packet Loss Rate (§8.134), as octets.
    MaximumPacketLossRate "Maximum Packet Loss Rate" "8.134";
    /// APN Rate Control Status (§8.135), as octets.
    ApnRateControlStatus "APN Rate Control Status" "8.135";
    /// Extended Trace Information (§8.136), as octets.
    ExtendedTraceInformation "Extended Trace Information" "8.136";
    /// Monitoring Event Extension Information (§8.137), as octets.
    MonitoringEventExtensionInformation "Monitoring Event Extension Information" "8.137";
    /// Additional RRM Policy Index (§8.138), as octets.
    AdditionalRrmPolicyIndex "Additional RRM Policy Index" "8.138";
    /// Services Authorized (§8.141), as octets.
    ServicesAuthorized "Services Authorized" "8.141";
    /// Bit Rate (§8.142), as octets.
    BitRate "Bit Rate" "8.142";
    /// PC5 QoS Flow (§8.143), as octets.
    Pc5QosFlow "PC5 QoS Flow" "8.143";
    /// SGi PtP Tunnel Address (§8.144), as octets.
    SgiPtpTunnelAddress "SGi PtP Tunnel Address" "8.144";
    /// PGW FQDN (§8.146), as octets.
    PgwFqdn "PGW FQDN" "8.146";
    /// Group Id (§8.147), as octets.
    GroupId "Group Id" "8.147";
    /// PSCell ID (§8.148), as octets.
    PscellId "PSCell ID" "8.148";
    /// UP Security Policy (§8.149), as octets.
    UpSecurityPolicy "UP Security Policy" "8.149";
    /// Alternative IMSI (§8.150), as octets.
    AlternativeImsi "Alternative IMSI" "8.150";
    /// NF Instance ID (§8.151), as octets.
    NfInstanceId "NF Instance ID" "8.151";
    /// Timer in Seconds (§8.152), as octets.
    TimerInSeconds "Timer in Seconds" "8.152";
    /// MDT Configuration NR (§8.153), as octets.
    MdtConfigurationNr "MDT Configuration NR" "8.153";
    /// URI (§8.154), as octets.
    Uri "URI" "8.154";
    /// Private Extension (§8.67), as octets. A message keeps it in `raw`.
    PrivateExtension "Private Extension" "8.67", secret;
}
