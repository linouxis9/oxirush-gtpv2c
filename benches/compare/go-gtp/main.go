// Runs one workload over a shared fixture. The verify command reports the
// values read and encoded bytes before any timing.
package main

import (
	"encoding/binary"
	"encoding/hex"
	"fmt"
	"os"
	"runtime"
	"strconv"
	"time"

	"github.com/wmnsk/go-gtp/gtpv2/ie"
	"github.com/wmnsk/go-gtp/gtpv2/message"
)

var sink uint64

func main() {
	if len(os.Args) != 4 {
		fmt.Fprintln(os.Stderr, "go-gtp WORKLOAD ROUNDS HEX")
		os.Exit(2)
	}
	rounds := must(strconv.Atoi(os.Args[2]))
	octets := must(hex.DecodeString(os.Args[3]))
	parsed, err := message.Parse(octets)
	if err != nil {
		fmt.Fprintln(os.Stderr, "go-gtp does not parse the message:", err)
		os.Exit(1)
	}
	call := func() {
		if _, err := message.Parse(octets); err != nil {
			panic(err)
		}
	}
	buffer := make([]byte, parsed.MarshalLen())
	switch os.Args[1] {
	case "verify":
		read(parsed, true)
		if err := parsed.MarshalTo(buffer); err != nil {
			panic(err)
		}
		fmt.Printf("wire %x\n", buffer)
		return
	case "decode":
	case "read":
		call = func() {
			m, err := message.Parse(octets)
			if err != nil {
				panic(err)
			}
			sink += read(m, false)
		}
	case "encode":
		call = func() {
			out := make([]byte, parsed.MarshalLen())
			if err := parsed.MarshalTo(out); err != nil {
				panic(err)
			}
			sink += uint64(len(out))
		}
	case "encode_into":
		call = func() {
			out := buffer[:parsed.MarshalLen()]
			if err := parsed.MarshalTo(out); err != nil {
				panic(err)
			}
			sink += uint64(len(out))
		}
	default:
		fmt.Fprintln(os.Stderr, "no workload", os.Args[1])
		os.Exit(2)
	}
	var before, after runtime.MemStats
	runtime.ReadMemStats(&before)
	call()
	runtime.ReadMemStats(&after)
	started := time.Now()
	for i := 0; i < rounds; i++ {
		call()
	}
	elapsed := time.Since(started)
	fmt.Fprintf(os.Stderr, "%s: %.0f ns a round (a note), %d allocations\n", os.Args[1], float64(elapsed.Nanoseconds())/float64(max(rounds, 1)), after.Mallocs-before.Mallocs)
	fmt.Println(sink)
}

// These fixtures use IPv4. Any failed accessor invalidates the comparison.
func must[T any](value T, err error) T {
	if err != nil {
		panic(err)
	}
	return value
}

// read and verify consume the same fields. Only verify reports individual values.
func read(m message.Message, verify bool) uint64 {
	var sum uint64
	field := func(name string, value uint64) {
		sum += value
		if verify {
			fmt.Printf("%s %d\n", name, value)
		}
	}
	octets := func(name string, i *ie.IE) {
		if i != nil {
			field(name, uint64(len(i.Payload)))
			field(name, uint64(i.Payload[0]))
		}
	}
	fteid := func(i *ie.IE) {
		if i != nil {
			field("teid", uint64(must(i.TEID())))
			field("interface", uint64(must(i.InterfaceType())))
			field("ipv4", uint64(binary.BigEndian.Uint32(must(i.IPv4()))))
		}
	}
	session := func(paa, ambr, pco *ie.IE) {
		if paa != nil {
			field("paa", uint64(binary.BigEndian.Uint32(must(paa.IPv4()))))
		}
		if ambr != nil {
			field("ambr-up", uint64(must(ambr.AggregateMaximumBitRateUp())))
			field("ambr-down", uint64(must(ambr.AggregateMaximumBitRateDown())))
		}
		octets("pco", pco)
	}
	field("sequence", uint64(m.Sequence()))
	switch request := m.(type) {
	case *message.CreateSessionRequest:
		octets("imsi", request.IMSI)
		octets("msisdn", request.MSISDN)
		octets("mei", request.MEI)
		if request.RATType != nil {
			field("rat", uint64(must(request.RATType.RATType())))
		}
		fteid(request.SenderFTEIDC)
		fteid(request.PGWS5S8FTEIDC)
		octets("apn", request.APN)
		if request.SelectionMode != nil {
			field("selection", uint64(must(request.SelectionMode.SelectionMode())))
		}
		if request.PDNType != nil {
			field("pdn", uint64(must(request.PDNType.PDNType())))
		}
		session(request.PAA, request.AMBR, request.PCO)
		for _, bearer := range request.BearerContextsToBeCreated {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					field("ebi", uint64(must(child.EPSBearerID())))
				case child.Type == ie.BearerQoS:
					field("qci", uint64(must(child.QCILabel())))
					field("priority", uint64(must(child.PriorityLevel())))
					field("mbr-up", must(child.MBRForUplink()))
				case child.Type == ie.FullyQualifiedTEID && (child.Instance() == 0 || child.Instance() == 2):
					fteid(child)
				}
			}
		}
		if request.Recovery != nil {
			field("recovery", uint64(must(request.Recovery.Recovery())))
		}
	case *message.CreateSessionResponse:
		if request.Cause != nil {
			field("cause", uint64(must(request.Cause.Cause())))
		}
		fteid(request.SenderFTEIDC)
		session(request.PAA, request.AMBR, request.PCO)
		for _, bearer := range request.BearerContextsCreated {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					field("ebi", uint64(must(child.EPSBearerID())))
				case child.Type == ie.Cause:
					field("cause", uint64(must(child.Cause())))
				case child.Type == ie.FullyQualifiedTEID && child.Instance() == 0:
					fteid(child)
				}
			}
		}
	case *message.ModifyBearerRequest:
		for _, bearer := range request.BearerContextsToBeModified {
			for _, child := range bearer.ChildIEs {
				switch {
				case child.Type == ie.EPSBearerID:
					field("ebi", uint64(must(child.EPSBearerID())))
				case child.Type == ie.FullyQualifiedTEID && child.Instance() == 0:
					fteid(child)
				}
			}
		}
	}
	return sum
}
